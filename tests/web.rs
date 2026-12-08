//! Integration tests for the web adapter: the Leptos router driven with `oneshot` on a
//! tempfile SQLite database. Every action posts to its server function as a plain form
//! (`Accept: text/html`, as a browser with JavaScript off sends it) and must answer with a
//! redirect to a page that shows the change (INV-5).

use std::path::Path;
use std::sync::{Arc, LazyLock};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use leptos::config::LeptosOptions;
use skillpath::agent::claude::{ClaudeTutor, Fault};
use skillpath::agent::model::{AgentError, Response, ScriptedModel};
use skillpath::db::{Answer, Db};
use skillpath::gap::{Gap, head_start};
use skillpath::graph::{SkillGraph, SkillId};
use skillpath::path::PathEdit;
use skillpath::profile::Goal;
use skillpath::progress::{Evidence, Outcome, StepState, derive_states, next_step};
use skillpath::web::{AppError, AppState, Commit, commit_version, router};
use tempfile::TempDir;
use tokio::runtime::Runtime;
use tower::ServiceExt;

/// One multi-threaded runtime for every test, as the server runs on one runtime.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("runtime")
});

fn run(test: impl Future<Output = ()> + Send + 'static) {
    RUNTIME.block_on(RUNTIME.spawn(test)).expect("test task");
}

struct App {
    router: Router,
    db: Db,
    graph: Arc<SkillGraph>,
    _dir: TempDir,
    path: std::path::PathBuf,
}

fn graph() -> Arc<SkillGraph> {
    Arc::new(SkillGraph::load("skills.json").expect("skills.json loads"))
}

fn options() -> LeptosOptions {
    LeptosOptions::builder().output_name("skillpath").build()
}

async fn open_at(path: &Path, graph: Arc<SkillGraph>, agent_on: bool) -> (Router, Db) {
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let db = Db::open(&url, &graph).await.expect("db opens");
    let state = AppState::new(db.clone(), graph, agent_on, options());
    (router(state), db)
}

async fn app() -> App {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("test.db");
    let graph = graph();
    let (router, db) = open_at(&path, graph.clone(), false).await;
    App {
        router,
        db,
        graph,
        _dir: dir,
        path,
    }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Reply {
    fn location(&self) -> &str {
        self.headers
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    }

    fn set_cookie(&self) -> Option<String> {
        self.headers
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(';').next().unwrap_or("").to_string())
    }

    /// The body without scripts and tags, whitespace collapsed.
    fn text(&self) -> String {
        let mut body = self.body.as_str();
        let mut visible = String::new();
        while let Some(start) = body.find("<script") {
            visible.push_str(&body[..start]);
            body = body[start..]
                .find("</script>")
                .map_or("", |end| &body[start + end + 9..]);
        }
        visible.push_str(body);
        let mut out = String::new();
        let mut in_tag = false;
        for c in visible.chars() {
            match c {
                '<' => {
                    in_tag = true;
                    out.push(' ');
                }
                '>' => in_tag = false,
                c if !in_tag => out.push(c),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The opening tag that contains `needle`.
    fn tag_with(&self, needle: &str) -> &str {
        let at = self.body.find(needle).unwrap_or_else(|| panic!("{needle}"));
        let start = self.body[..at].rfind('<').unwrap_or(0);
        let end = at + self.body[at..].find('>').unwrap_or(0);
        &self.body[start..=end]
    }

    /// Asserts a plain form post answered with a redirect to `location` (INV-5).
    fn assert_redirect(&self, location: &str) {
        assert!(
            self.status == StatusCode::FOUND || self.status == StatusCode::SEE_OTHER,
            "{} {}",
            self.status,
            self.body
        );
        assert_eq!(self.location(), location);
    }
}

async fn send(router: &Router, request: Request<Body>) -> Reply {
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("router answers");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    Reply {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

async fn get(router: &Router, uri: &str, cookie: Option<&str>) -> Reply {
    let mut request = Request::get(uri).header(header::ACCEPT, "text/html");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    send(router, request.body(Body::empty()).expect("request")).await
}

fn encode(fields: &[(&str, String)]) -> String {
    fields
        .iter()
        .map(|(k, v)| format!("{}={}", percent(k), percent(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn percent(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A plain form post, as a browser with JavaScript off sends it.
async fn post(
    router: &Router,
    uri: &str,
    fields: &[(&str, String)],
    cookie: Option<&str>,
) -> Reply {
    let mut request = Request::post(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::ACCEPT, "text/html");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    send(
        router,
        request.body(Body::from(encode(fields))).expect("request"),
    )
    .await
}

/// Posts a profile form: every field is sent as `form[<field>]`, as the page names them.
async fn post_form(
    router: &Router,
    uri: &str,
    fields: &[(&str, String)],
    cookie: Option<&str>,
) -> Reply {
    let named: Vec<(String, String)> = fields
        .iter()
        .map(|(k, v)| (format!("form[{k}]"), v.clone()))
        .collect();
    let borrowed: Vec<(&str, String)> =
        named.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    post(router, uri, &borrowed, cookie).await
}

const SAVE: &str = "/api/save_profile";
const CREATE: &str = "/api/create_profile";
const SELECT: &str = "/api/select_profile";
const ADD_GAP: &str = "/api/add_gap";
const REMOVE_GAP: &str = "/api/remove_gap";
const SUBMIT_CHECK: &str = "/api/submit_check";
const RETRY_REVIEW: &str = "/api/retry_review";

/// Sam's profile form as the page renders it, with the goal fields replaced.
fn sam_form(goal: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut fields: Vec<(&'static str, String)> = vec![
        ("name", "Sam (demo)".into()),
        ("s0_skill", "26".into()),
        ("s0_level", "4".into()),
        ("s0_years", "0".into()),
        ("s0_note", String::new()),
        ("s1_skill", "7".into()),
        ("s1_level", "4".into()),
        ("s1_years", "0".into()),
        ("s1_note", String::new()),
        ("s2_skill", "9".into()),
        ("s2_level", "3".into()),
        ("s2_years", "0".into()),
        ("s2_note", String::new()),
        ("s3_skill", "33".into()),
        ("s3_level", "3".into()),
        ("s3_years", "0".into()),
        ("s3_note", String::new()),
        ("new_skill", String::new()),
        ("new_level", "3".into()),
        ("new_years", String::new()),
        ("new_note", String::new()),
    ];
    for (k, v) in goal {
        fields.push((k, (*v).to_string()));
    }
    fields
}

fn stack(id: &str) -> [(&'static str, &str); 2] {
    [("goal_kind", "stack"), ("goal_skill", id)]
}

fn set(fields: &mut [(&'static str, String)], key: &str, value: &str) {
    for (k, v) in fields.iter_mut() {
        if *k == key {
            *v = value.to_string();
        }
    }
}

async fn versions(app: &App, id: i64) -> usize {
    let (_, history) = app
        .db
        .load_profile(&app.graph, id)
        .await
        .expect("load")
        .expect("profile exists");
    history.len()
}

/// Follows a redirect and returns the page it names.
async fn follow(app: &App, reply: &Reply, cookie: Option<&str>) -> Reply {
    get(&app.router, reply.location(), cookie).await
}

// REQ-19 and the D1 shell: with no key and an empty DB, every page is 200, renders inside
// the app shell and shows "Offline mode".
#[test]
fn offline_start_serves_every_page_in_the_shell() {
    run(async {
        let app = app().await;
        for uri in [
            "/profile",
            "/gaps",
            "/profile/new",
            "/",
            "/path",
            "/path/steps/1/check",
            "/path/versions",
        ] {
            let reply = get(&app.router, uri, None).await;
            assert_eq!(reply.status, StatusCode::OK, "{uri}");
            assert!(reply.body.contains("Offline mode"), "{uri}");
            assert!(!reply.body.contains("Agent on"), "{uri}");
            assert!(
                reply.body.contains(r#"action="/api/select_profile""#),
                "{uri}"
            );
            let nav = &reply.body[reply.body.find(r#"aria-label="Main""#).expect("main nav")..];
            let nav = &nav[..nav.find("</nav>").expect("nav ends")];
            for link in ["/", "/path", "/path/versions", "/profile", "/gaps"] {
                assert!(nav.contains(&format!(r#"href="{link}""#)), "{uri} {link}");
            }
            assert!(reply.body.contains(r#"data-slot="status-chips""#), "{uri}");
            assert!(reply.body.contains("/pkg/skillpath.css"), "{uri}");
        }
        let current = get(&app.router, "/gaps", None).await;
        assert!(
            current
                .body
                .contains(r#"<a href="/gaps" aria-current="page""#)
        );
        assert!(
            !current
                .body
                .contains(r#"<a href="/profile" aria-current="page""#)
        );
        // `/` is the dashboard now, not a redirect to `/profile`.
        let root = get(&app.router, "/", None).await;
        assert_eq!(root.status, StatusCode::OK);
        assert!(root.text().contains("Next step"));
        assert!(root.body.contains(r#"<a href="/" aria-current="page""#));
        for uri in ["/", "/path", "/path/steps/1/check"] {
            let page = get(&app.router, uri, None).await;
            assert!(page.text().contains("source: graph"), "{uri}");
        }
    });
}

// INV-5: every page form posts to its server function, and every post answers with a
// redirect to a page.
#[test]
fn every_post_answers_with_a_redirect() {
    run(async {
        let app = app().await;
        let profile = get(&app.router, "/profile", None).await;
        assert!(
            profile
                .body
                .contains(r#"<form action="/api/save_profile" method="post""#)
        );
        let new = get(&app.router, "/profile/new", None).await;
        assert!(
            new.body
                .contains(r#"<form action="/api/create_profile" method="post""#)
        );
        let gaps = get(&app.router, "/gaps", None).await;
        assert!(
            gaps.body
                .contains(r#"<form action="/api/remove_gap" method="post""#)
        );
        let check = get(&app.router, "/path/steps/1/check", None).await;
        assert!(
            check
                .body
                .contains(r#"<form action="/api/submit_check" method="post""#)
        );
        assert!(
            gaps.body
                .contains(r#"<form action="/api/add_gap" method="post""#)
        );

        let save = post_form(&app.router, SAVE, &sam_form(&stack("5000")), None).await;
        save.assert_redirect("/profile?saved=1");
        let create = post_form(
            &app.router,
            CREATE,
            &[
                ("name", "Alex".into()),
                ("goal_kind", "stack".into()),
                ("goal_skill", "5000".into()),
            ],
            None,
        )
        .await;
        create.assert_redirect("/profile?new=1");
        let select = post(&app.router, SELECT, &[("profile", "1".into())], None).await;
        select.assert_redirect("/profile");
        let remove = post(
            &app.router,
            REMOVE_GAP,
            &[("gap", "concept:ownership".into())],
            None,
        )
        .await;
        remove.assert_redirect("/gaps?created=2");
        let add = post(
            &app.router,
            ADD_GAP,
            &[("gap", "concept:ownership".into())],
            None,
        )
        .await;
        add.assert_redirect("/gaps?created=3");
        let submit = post(
            &app.router,
            SUBMIT_CHECK,
            &[("step", "skill:5000".into()), ("choice", "0".into())],
            None,
        )
        .await;
        submit.assert_redirect("/path/steps/1/check?result=correct");
        // Offline, the answer has no explanation to grade: an invalid retry, still a redirect.
        let retry = post(&app.router, RETRY_REVIEW, &[("evidence", "1".into())], None).await;
        retry.assert_redirect("/path?error=invalid");
        for reply in [save, create, select, remove, add, submit, retry] {
            assert_eq!(follow(&app, &reply, None).await.status, StatusCode::OK);
        }
    });
}

// REQ-01: seeding an empty DB gives Sam (demo) with path v1, and runs only once.
#[test]
fn seed_creates_sam_once() {
    run(async {
        let app = app().await;
        let profiles = app.db.list_profiles().await.expect("list");
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Sam (demo)");
        let (profile, history) = app
            .db
            .load_profile(&app.graph, profiles[0].id)
            .await
            .expect("load")
            .expect("exists");
        let claims: Vec<(SkillId, u8)> = profile
            .skills
            .iter()
            .map(|c| (c.skill, c.level.get()))
            .collect();
        assert_eq!(
            claims,
            vec![
                (SkillId::TYPESCRIPT, 4),
                (SkillId::JAVASCRIPT, 4),
                (SkillId::REACT_JS, 3),
                (SkillId::NODE_JS, 3)
            ]
        );
        assert_eq!(profile.goal, Goal::Stack(SkillId::RUST));
        assert_eq!(history.len(), 1);
        assert_eq!(history.current().number, 1);

        let page = get(&app.router, "/profile", None).await;
        assert!(page.body.contains(r#"value="Sam (demo)""#));
        assert!(page.text().contains("Goal: Stack: Rust"));

        let (_, db) = open_at(&app.path, app.graph.clone(), false).await;
        assert_eq!(db.list_profiles().await.expect("list").len(), 1);
    });
}

// REQ-02: creating a profile stores it with path v1 and selects it.
#[test]
fn create_profile_selects_it() {
    run(async {
        let app = app().await;
        let fields = vec![
            ("name", "Alex".to_string()),
            ("goal_kind", "stack".into()),
            ("goal_skill", "52".into()),
            ("new_skill", "26".into()),
            ("new_level", "5".into()),
            ("new_years", "6".into()),
            ("new_note", "Daily at work".into()),
        ];
        let reply = post_form(&app.router, CREATE, &fields, None).await;
        reply.assert_redirect("/profile?new=1");
        let cookie = reply.set_cookie().expect("profile cookie");
        assert!(cookie.starts_with("profile="), "{cookie}");

        let profiles = app.db.list_profiles().await.expect("list");
        assert_eq!(profiles.len(), 2);
        let alex = &profiles[1];
        assert_eq!(alex.name, "Alex");
        assert_eq!(cookie, format!("profile={}", alex.id));
        assert_eq!(versions(&app, alex.id).await, 1);

        let page = follow(&app, &reply, Some(&cookie)).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.body.contains(r#"value="Alex""#));
        assert!(page.body.contains("Daily at work"));
        assert!(page.text().contains("Profile created with path v1."));

        let bad = post_form(&app.router, CREATE, &[("name", String::new())], None).await;
        assert!(
            bad.location().starts_with("/profile/new?invalid="),
            "{}",
            bad.location()
        );
        assert!(bad.set_cookie().is_none());
        let page = follow(&app, &bad, None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.text().contains("Enter a name."));
        assert!(page.text().contains("Some fields need a fix."));
        assert_eq!(app.db.list_profiles().await.expect("list").len(), 2);
    });
}

// REQ-02: the switcher lists both profiles and sets the cookie; a bad cookie falls back.
#[test]
fn switcher_selects_profiles() {
    run(async {
        let app = app().await;
        let fields = vec![
            ("name", "Alex".to_string()),
            ("goal_kind", "role".into()),
            ("goal_text", "Backend developer".into()),
        ];
        post_form(&app.router, CREATE, &fields, None).await;
        let profiles = app.db.list_profiles().await.expect("list");
        let (sam, alex) = (profiles[0].id, profiles[1].id);

        let page = get(&app.router, "/profile", None).await;
        assert!(page.body.contains(&format!(
            r#"<option value="{sam}" selected>Sam (demo)</option>"#
        )));
        assert!(
            page.body
                .contains(&format!(r#"<option value="{alex}">Alex</option>"#))
        );

        let reply = post(
            &app.router,
            SELECT,
            &[("profile", alex.to_string()), ("next", "/gaps".into())],
            None,
        )
        .await;
        reply.assert_redirect("/gaps");
        let cookie = reply.set_cookie().expect("cookie");
        assert_eq!(cookie, format!("profile={alex}"));
        let page = get(&app.router, "/profile", Some(&cookie)).await;
        assert!(page.body.contains(r#"value="Alex""#));

        for cookie in ["profile=999", "profile=abc"] {
            let page = get(&app.router, "/profile", Some(cookie)).await;
            assert_eq!(page.status, StatusCode::OK);
            assert!(page.body.contains(r#"value="Sam (demo)""#), "{cookie}");
        }

        let unknown = post(&app.router, SELECT, &[("profile", "999".into())], None).await;
        unknown.assert_redirect("/profile");
        assert!(unknown.set_cookie().is_none());
    });
}

// REQ-02: reopening the same DB file gives the same profiles, goals and path versions.
#[test]
fn restart_keeps_everything() {
    run(async {
        let app = app().await;
        let fields = vec![
            ("name", "Alex".to_string()),
            ("goal_kind", "project".into()),
            ("goal_text", "axum API".into()),
            ("new_skill", "52".into()),
            ("new_level", "2".into()),
            ("new_years", "1".into()),
        ];
        post_form(&app.router, CREATE, &fields, None).await;
        post(
            &app.router,
            REMOVE_GAP,
            &[("gap", "concept:ownership".into())],
            None,
        )
        .await;

        let before_list = app.db.list_profiles().await.expect("list");
        let mut before = Vec::new();
        for p in &before_list {
            before.push(app.db.load_profile(&app.graph, p.id).await.expect("load"));
        }
        let (router, db) = open_at(&app.path, app.graph.clone(), false).await;
        let after_list = db.list_profiles().await.expect("list");
        assert_eq!(before_list, after_list);
        for (p, expected) in after_list.iter().zip(before) {
            let loaded = db.load_profile(&app.graph, p.id).await.expect("load");
            assert_eq!(loaded, expected);
        }
        assert_eq!(versions(&app, after_list[0].id).await, 2);
        let page = get(&router, "/gaps", None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.text().contains("Path v2"));
    });
}

/// Goal form fields, the stored goal, and markup the reloaded page must contain.
type GoalCase = (&'static [(&'static str, &'static str)], Goal, &'static str);

// REQ-03: Role, Project and Stack goals are saved and shown after reload; every kind's
// field is in the page, so no CSS `:has()` is needed to enter one.
#[test]
fn goal_kinds_round_trip() {
    run(async {
        let app = app().await;
        let id = app.db.list_profiles().await.expect("list")[0].id;
        let cases: [GoalCase; 3] = [
            (
                &[("goal_kind", "role"), ("goal_text", "Backend developer")],
                Goal::Role("Backend developer".into()),
                r#"value="Backend developer""#,
            ),
            (
                &[("goal_kind", "project"), ("goal_text", "axum API")],
                Goal::Project("axum API".into()),
                r#"value="axum API""#,
            ),
            (
                &[("goal_kind", "stack"), ("goal_skill", "5000")],
                Goal::Stack(SkillId::RUST),
                r#"<option value="5000" selected>Rust</option>"#,
            ),
        ];
        for (goal_fields, goal, shown) in cases {
            let reply = post_form(&app.router, SAVE, &sam_form(goal_fields), None).await;
            assert!(
                reply.location().starts_with("/profile?saved=1"),
                "{}",
                reply.body
            );
            let profiles = app.db.list_profiles().await.expect("list");
            assert_eq!(profiles[0].goal, goal);
            let page = follow(&app, &reply, None).await;
            assert!(page.body.contains(shown), "{shown}");
            let kind = goal_fields[0].1;
            let radio = page.tag_with(&format!(r#"id="goal-kind-{kind}""#));
            assert!(radio.contains(r#"name="form[goal_kind]""#), "{radio}");
            assert!(radio.contains(" checked"), "{radio}");
            assert!(!radio.contains("sr-only"), "the radio is visible: {radio}");
            assert!(
                page.body
                    .contains(r#"id="goal_text" name="form[goal_text]""#)
            );
            assert!(
                page.body
                    .contains(r#"id="goal_skill" name="form[goal_skill]""#)
            );
        }
        assert_eq!(versions(&app, id).await, 4);

        for kind in ["role", "project"] {
            let reply = post_form(
                &app.router,
                SAVE,
                &sam_form(&[("goal_kind", kind), ("goal_text", "  ")]),
                None,
            )
            .await;
            assert!(reply.location().starts_with("/profile?invalid="));
            let page = follow(&app, &reply, None).await;
            assert!(page.text().contains("Enter a goal."));
        }
        assert_eq!(versions(&app, id).await, 4);
    });
}

// REQ-04: bad years redirect to the form with the message under the field and values kept.
#[test]
fn bad_years_rerender_with_values_kept() {
    run(async {
        let app = app().await;
        let mut fields = sam_form(&stack("5000"));
        set(&mut fields, "s3_years", "99");
        set(&mut fields, "s3_note", "Express APIs & <script>");
        set(&mut fields, "s0_years", "6");
        let reply = post_form(&app.router, SAVE, &fields, None).await;
        assert!(
            reply.location().starts_with("/profile?invalid="),
            "{}",
            reply.location()
        );
        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        let years = page.tag_with(r#"id="s3_years""#);
        assert!(years.contains(r#"value="99""#), "{years}");
        assert!(
            years.contains(r#"aria-label="Years with Node.js""#),
            "{years}"
        );
        assert!(years.contains(r#"aria-invalid="true""#), "{years}");
        assert!(
            years.contains(r#"aria-describedby="s3_years-error""#),
            "{years}"
        );
        assert!(page.body.contains(
            r#"<p id="s3_years-error" class="mt-1 text-xs text-destructive">Years must be 0 to 50."#
        ));
        assert!(page.tag_with(r#"id="s0_years""#).contains(r#"value="6""#));
        assert!(page.body.contains("Express APIs &amp; &lt;script&gt;"));
        assert!(!page.body.contains("APIs & <script>"));
        assert!(page.text().contains("Some fields need a fix."));
        // Visible labels name these inputs, and the server, not maxlength, limits length.
        for id in [r#"id="name""#, r#"id="goal_text""#, r#"id="s3_note""#] {
            let tag = page.tag_with(id);
            assert!(!tag.contains("maxlength"), "{tag}");
            if id != r#"id="s3_note""# {
                assert!(!tag.contains("aria-label"), "{tag}");
            }
        }

        let (profile, _) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        assert_eq!(
            profile.skills[3].years, 0,
            "nothing saved on a rejected form"
        );

        let stale = get(&app.router, "/profile?invalid=12345", None).await;
        assert_eq!(stale.status, StatusCode::OK);
        assert!(stale.body.contains(r#"value="Sam (demo)""#));

        // The rejected edit form belongs to Sam: with another profile selected, the same
        // link shows that profile instead of Sam's rejected values.
        let alex = [
            ("name", "Alex".to_string()),
            ("goal_kind", "role".into()),
            ("goal_text", "Backend developer".into()),
        ];
        let created = post_form(&app.router, CREATE, &alex, None).await;
        let cookie = created.set_cookie().expect("cookie");
        let other = get(&app.router, reply.location(), Some(&cookie)).await;
        assert_eq!(other.status, StatusCode::OK);
        assert!(other.body.contains(r#"value="Alex""#));
        assert!(!other.body.contains(r#"value="99""#));
        assert!(!other.text().contains("Some fields need a fix."));
    });
}

// REQ-04: missing level, unknown skill, duplicate skill and empty name are field errors.
#[test]
fn other_field_errors() {
    run(async {
        let app = app().await;
        let cases: [(&str, &str, &str); 5] = [
            ("s1_level", "", "Choose a level from 1 to 5."),
            (
                "new_skill",
                "424242",
                "Choose a skill from the skill graph.",
            ),
            ("new_skill", "26", "This skill is already on your profile."),
            ("name", " ", "Enter a name."),
            (
                "s0_note",
                &"x".repeat(201),
                "Keep the note to 200 characters or fewer.",
            ),
        ];
        for (key, value, message) in cases {
            let mut fields = sam_form(&stack("5000"));
            set(&mut fields, key, value);
            let reply = post_form(&app.router, SAVE, &fields, None).await;
            assert!(reply.location().starts_with("/profile?invalid="), "{key}");
            let page = follow(&app, &reply, None).await;
            assert!(page.text().contains(message), "{key}: {message}");
            assert!(page.body.contains(r#"aria-invalid="true""#), "{key}");
        }
    });
}

// REQ-02: saving with the same goal stores the profile but appends no version.
#[test]
fn unchanged_goal_appends_no_version() {
    run(async {
        let app = app().await;
        let mut fields = sam_form(&stack("5000"));
        set(&mut fields, "s2_level", "5");
        fields.push(("s1_remove", "1".into()));
        set(&mut fields, "new_skill", "52");
        set(&mut fields, "new_years", "2");
        let reply = post_form(&app.router, SAVE, &fields, None).await;
        reply.assert_redirect("/profile?saved=1");
        assert_eq!(versions(&app, 1).await, 1);
        let (profile, _) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        let claims: Vec<(SkillId, u8)> = profile
            .skills
            .iter()
            .map(|c| (c.skill, c.level.get()))
            .collect();
        assert_eq!(
            claims,
            vec![
                (SkillId::TYPESCRIPT, 4),
                (SkillId::REACT_JS, 5),
                (SkillId::NODE_JS, 3),
                (SkillId::GOLANG, 3)
            ]
        );
        let page = follow(&app, &reply, None).await;
        assert!(page.text().contains("Profile saved."));
    });
}

// REQ-02: changing the goal creates version n+1 through PathEdit::ChangeGoal.
#[test]
fn goal_change_creates_a_version() {
    run(async {
        let app = app().await;
        let reply = post_form(&app.router, SAVE, &sam_form(&stack("52")), None).await;
        reply.assert_redirect("/profile?saved=1&created=2");
        let (profile, history) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        assert_eq!(profile.goal, Goal::Stack(SkillId::GOLANG));
        assert_eq!(history.len(), 2);
        assert_eq!(history.current().goal, Goal::Stack(SkillId::GOLANG));
        assert_eq!(history.current().gaps, vec![Gap::Skill(SkillId::GOLANG)]);
        assert_eq!(history.versions()[0].goal, Goal::Stack(SkillId::RUST));
        let page = follow(&app, &reply, None).await;
        assert!(page.text().contains("Profile saved. Path v2 created."));

        let bad = post_form(&app.router, SAVE, &sam_form(&stack("424242")), None).await;
        let page = follow(&app, &bad, None).await;
        assert!(page.text().contains("Choose a stack from the skill graph."));
        assert_eq!(versions(&app, 1).await, 2);
    });
}

// REQ-07: the head start comes before the gap table; a goal with no node shows 0 of 0.
#[test]
fn head_start_before_the_gap_table() {
    run(async {
        let app = app().await;
        let (profile, _) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        let hs = head_start(&app.graph, &profile).expect("head start");
        assert!(hs.covered > 0);
        let page = get(&app.router, "/gaps", None).await;
        let sentence = format!(
            "Head start: {} of {} concepts already covered",
            hs.covered, hs.total
        );
        assert!(page.text().contains(&sentence), "{}", page.text());
        let head = page.body.find("Head start:").expect("head start shown");
        let table = page.body.find("<table").expect("gap table shown");
        assert!(head < table);

        post_form(
            &app.router,
            SAVE,
            &sam_form(&[("goal_kind", "project"), ("goal_text", "A CLI for my team")]),
            None,
        )
        .await;
        let page = get(&app.router, "/gaps", None).await;
        assert!(
            page.text()
                .contains("Head start: 0 of 0 concepts already covered")
        );
        assert!(page.text().contains("Add gaps by hand."));
    });
}

// REQ-08: removing a gap creates version n+1 without it; a missing gap creates nothing.
#[test]
fn remove_gap() {
    run(async {
        let app = app().await;
        let gap = [("gap", "concept:ownership".to_string())];
        let reply = post(&app.router, REMOVE_GAP, &gap, None).await;
        reply.assert_redirect("/gaps?created=2");
        let (_, history) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        assert_eq!(history.len(), 2);
        assert!(!history.current().gaps.contains(&Gap::Concept("ownership")));
        assert!(
            history.versions()[0]
                .gaps
                .contains(&Gap::Concept("ownership"))
        );

        let page = follow(&app, &reply, None).await;
        assert!(page.text().contains("Path v2 created."));
        assert!(
            !page
                .body
                .contains(r#"<input type="hidden" name="gap" value="concept:ownership">"#)
        );

        let again = post(&app.router, REMOVE_GAP, &gap, None).await;
        again.assert_redirect("/gaps?error=missing");
        assert_eq!(versions(&app, 1).await, 2);
        let page = follow(&app, &again, None).await;
        assert!(page.text().contains("That gap is not on your path."));
    });
}

// REQ-08: adding a gap creates version n+1 with it; present or unknown gaps create nothing.
#[test]
fn add_gap() {
    run(async {
        let app = app().await;
        let page = get(&app.router, "/gaps", None).await;
        assert!(
            page.body
                .contains(r#"<option value="skill:52">Golang</option>"#)
        );
        assert!(!page.body.contains(r#"<option value="concept:ownership">"#));

        let reply = post(&app.router, ADD_GAP, &[("gap", "skill:52".into())], None).await;
        reply.assert_redirect("/gaps?created=2");
        let (_, history) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        assert!(
            history
                .current()
                .gaps
                .contains(&Gap::Skill(SkillId::GOLANG))
        );

        let cases = [
            ("skill:52", "/gaps?error=present"),
            ("concept:ownership", "/gaps?error=present"),
            ("skill:424242", "/gaps?error=unknown"),
            ("concept:nope", "/gaps?error=unknown"),
            ("rust", "/gaps?error=unknown"),
        ];
        for (value, location) in cases {
            let reply = post(&app.router, ADD_GAP, &[("gap", value.into())], None).await;
            reply.assert_redirect(location);
        }
        assert_eq!(versions(&app, 1).await, 2);
        let page = get(&app.router, "/gaps?error=present", None).await;
        assert!(page.text().contains("That gap is already on your path."));
        let page = get(&app.router, "/gaps?error=%3Cb%3Eecho", None).await;
        assert!(
            !page.text().contains("echo"),
            "unknown codes are not echoed"
        );
    });
}

// REQ-08 conflict: when another save took the version number, the edit retries once with
// the next number; a second conflict is an error alert, never a 500 page.
#[test]
fn version_conflict_retries_once_then_alerts() {
    run(async {
        let app = app().await;
        let (profile, stale) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        // Another edit lands first and takes v2.
        post(
            &app.router,
            REMOVE_GAP,
            &[("gap", "concept:ownership".into())],
            None,
        )
        .await
        .assert_redirect("/gaps?created=2");

        let db = app.db.clone();
        let store = |version: skillpath::path::PathVersion| {
            let db = db.clone();
            Box::pin(async move { db.append_version(1, &version).await })
                as skillpath::web::server::Step<'static, (), skillpath::db::DbError>
        };
        let edit = PathEdit::AddGap(Gap::Skill(SkillId::GOLANG));

        // The retry reloads the stored history and takes v3.
        let fresh_db = app.db.clone();
        let fresh_graph = app.graph.clone();
        let outcome = commit_version(
            &app.graph,
            &profile,
            stale.clone(),
            &edit,
            move || {
                Box::pin(async move {
                    Ok::<_, AppError>(
                        fresh_db
                            .load_profile(&fresh_graph, 1)
                            .await?
                            .expect("exists")
                            .1,
                    )
                })
            },
            store,
        )
        .await
        .expect("no internal error");
        assert!(matches!(outcome, Commit::Created(3)), "{outcome:?}");

        // When the retry conflicts as well, the outcome is a conflict, not an error.
        let stale_again = stale.clone();
        let outcome = commit_version(
            &app.graph,
            &profile,
            stale,
            &PathEdit::AddGap(Gap::Skill(SkillId(90))),
            move || Box::pin(async move { Ok::<_, AppError>(stale_again) }),
            store,
        )
        .await
        .expect("no internal error");
        assert!(matches!(outcome, Commit::Conflict), "{outcome:?}");
        assert_eq!(versions(&app, 1).await, 3);

        let page = get(&app.router, "/gaps?error=conflict", None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(
            page.text()
                .contains("Another edit created the same path version.")
        );
        let page = get(&app.router, "/profile?error=conflict", None).await;
        assert!(
            page.text()
                .contains("Another save created the same path version.")
        );
    });
}

// INV-5: an internal failure in a form action still redirects to the page, which shows an
// error alert, so a failed save never looks like nothing happened.
#[test]
fn internal_failure_redirects_to_an_error_alert() {
    run(async {
        let app = app().await;
        let url = format!("sqlite://{}", app.path.display());
        let pool = sqlx::SqlitePool::connect(&url).await.expect("connect");
        sqlx::query(
            "CREATE TRIGGER fail_versions BEFORE INSERT ON path_versions \
             BEGIN SELECT RAISE(ABORT, 'disk says no'); END",
        )
        .execute(&pool)
        .await
        .expect("trigger");
        pool.close().await;

        let reply = post(&app.router, ADD_GAP, &[("gap", "skill:52".into())], None).await;
        reply.assert_redirect("/gaps?error=server");
        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.text().contains("Something went wrong on the server."));

        let reply = post_form(&app.router, SAVE, &sam_form(&stack("52")), None).await;
        reply.assert_redirect("/profile?error=server");
        let page = follow(&app, &reply, None).await;
        assert!(page.text().contains("Something went wrong on the server."));
        assert_eq!(versions(&app, 1).await, 1);
    });
}

// REQ-08 conflict: many gap edits racing on one profile all answer with a redirect, and
// every created version is stored once.
#[test]
fn racing_gap_edits_never_fail() {
    run(async {
        let app = app().await;
        let gaps = [
            "skill:52", "skill:90", "skill:26", "skill:7", "skill:9", "skill:33",
        ];
        let replies = futures_join(&app, &gaps).await;
        let mut created = 0;
        for reply in &replies {
            assert!(
                reply.status == StatusCode::FOUND,
                "{} {}",
                reply.status,
                reply.body
            );
            let to = reply.location();
            if to.starts_with("/gaps?created=") {
                created += 1;
            } else {
                assert_eq!(to, "/gaps?error=conflict");
            }
        }
        assert!(created > 0);
        assert_eq!(versions(&app, 1).await, 1 + created);
    });
}

async fn futures_join(app: &App, gaps: &[&str]) -> Vec<Reply> {
    let mut handles = Vec::new();
    for gap in gaps {
        let router = app.router.clone();
        let gap = (*gap).to_string();
        handles.push(tokio::spawn(async move {
            post(&router, ADD_GAP, &[("gap", gap)], None).await
        }));
    }
    let mut replies = Vec::new();
    for handle in handles {
        replies.push(handle.await.expect("task"));
    }
    replies
}

// INV-3: with the agent on, the pages say so; the key value never reaches the DB.
#[test]
fn agent_flag_only() {
    run(async {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("agent.db");
        let (router, _) = open_at(&path, graph(), true).await;
        let page = get(&router, "/profile", None).await;
        assert!(page.body.contains("Agent on"));
        assert!(!page.body.contains("Offline mode"));
    });
}

// ---- Story 3: path, step checks, evidence, dashboard and version diff ----

async fn evidence(app: &App) -> Vec<Answer> {
    app.db.load_evidence(1).await.expect("evidence")
}

async fn current_steps(app: &App) -> Vec<(String, Option<usize>, usize)> {
    let (_, history) = app
        .db
        .load_profile(&app.graph, 1)
        .await
        .expect("load")
        .expect("profile exists");
    history
        .current()
        .steps
        .iter()
        .map(|s| {
            (
                s.key.to_string(),
                s.concept.map(|c| c.answer),
                s.concept.map_or(2, |c| c.options.len()),
            )
        })
        .collect()
}

async fn submit(app: &App, step: &str, choice: &str, explanation: &str) -> Reply {
    post(
        &app.router,
        SUBMIT_CHECK,
        &[
            ("step", step.to_string()),
            ("choice", choice.to_string()),
            ("explanation", explanation.to_string()),
        ],
        None,
    )
    .await
}

// REQ-14: the check page posts an ActionForm to submit_check with option radios, the
// explanation field and the stable step key.
#[test]
fn check_page_has_the_form() {
    run(async {
        let app = app().await;
        let page = get(&app.router, "/path/steps/1/check", None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(
            page.body
                .contains(r#"<form action="/api/submit_check" method="post""#)
        );
        assert!(page.body.contains(r#"name="choice""#));
        assert!(
            page.tag_with(r#"name="choice""#)
                .contains(r#"type="radio""#)
        );
        assert!(
            page.body
                .contains(r#"<textarea id="explanation" name="explanation""#)
        );
        assert!(
            page.tag_with(r#"name="step""#)
                .contains(r#"value="skill:5000""#)
        );
        assert!(page.text().contains("Have you worked through Rust?"));
        assert!(page.text().contains("Step 1 of"));
    });
}

// REQ-13, REQ-14: a correct answer appends an evidence row, redirects to the result, and
// the page shows "Correct" from the graph with the step Done and the explanation.
#[test]
fn correct_answer_marks_the_step_done() {
    run(async {
        let app = app().await;
        let reply = submit(&app, "skill:5000", "0", "  I wrote a CLI in it  ").await;
        reply.assert_redirect("/path/steps/1/check?result=correct");
        let rows = evidence(&app).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].evidence.version, 1);
        assert_eq!(rows[0].evidence.step.as_str(), "skill:5000");
        assert_eq!(rows[0].evidence.outcome, Outcome::Correct);
        assert_eq!(rows[0].choice, Some(0));
        assert_eq!(rows[0].note.as_deref(), Some("I wrote a CLI in it"));

        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("Correct source: graph"), "{text}");
        assert!(text.contains("Step 1 is done."));
        assert!(text.contains("Done"));
        assert!(text.contains("Your explanation"));
        assert!(text.contains("I wrote a CLI in it"));
        assert!(text.contains("Answer again"));

        let path = get(&app.router, "/path?step=1", None).await;
        assert!(path.text().contains("1 · Done"));
    });
}

// REQ-13: a wrong answer is stored as Incorrect; the step stays open with "Try again".
#[test]
fn wrong_answer_keeps_the_step_open() {
    run(async {
        let app = app().await;
        let steps = current_steps(&app).await;
        let (index, (key, answer, options)) = steps
            .iter()
            .enumerate()
            .find(|(_, s)| s.1.is_some())
            .expect("a concept step");
        let n = index + 1;
        let wrong = (answer.expect("answer") + 1) % options;
        let reply = submit(&app, key, &wrong.to_string(), "").await;
        reply.assert_redirect(&format!("/path/steps/{n}/check?result=wrong"));
        let rows = evidence(&app).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].evidence.outcome, Outcome::Incorrect);
        assert_eq!(rows[0].choice, Some(u32::try_from(wrong).expect("small")));
        assert_eq!(rows[0].note, None);

        let page = follow(&app, &reply, None).await;
        let text = page.text();
        assert!(text.contains("Not quite source: graph"), "{text}");
        assert!(text.contains("Try again"));
        assert!(!text.contains("Your explanation"));
        assert!(!text.contains(&format!("Step {n} is done.")));
        let path = get(&app.router, &format!("/path?step={n}"), None).await;
        assert!(!path.text().contains(&format!("{n} · Done")));
    });
}

// REQ-14 and INV-4: an over-long explanation, an unknown step key and a missing or
// out-of-range choice store nothing and redirect to an alert, never a 500.
#[test]
fn invalid_checks_store_nothing() {
    run(async {
        let app = app().await;
        let long = "x".repeat(501);
        let reply = submit(&app, "skill:5000", "0", &long).await;
        reply.assert_redirect("/path/steps/1/check?error=long");
        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(
            page.text()
                .contains("Keep the explanation to 500 characters")
        );

        let exactly = "y".repeat(500);
        let ok = submit(&app, "skill:5000", "1", &exactly).await;
        ok.assert_redirect("/path/steps/1/check?result=wrong");
        assert_eq!(evidence(&app).await.len(), 1);

        for (step, choice) in [
            ("skill:5000", ""),
            ("skill:5000", "2"),
            ("skill:5000", "-1"),
        ] {
            let reply = submit(&app, step, choice, "").await;
            reply.assert_redirect("/path/steps/1/check?error=invalid");
        }
        let reply = submit(&app, "concept:no-such-thing", "0", "").await;
        reply.assert_redirect("/path?error=invalid");
        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.text().contains("That step is no longer on your path."));
        assert_eq!(evidence(&app).await.len(), 1);
    });
}

// REQ-16: the dashboard shows the next step, the head start and progress; after a correct
// answer the next step moves on and the done count goes up by one.
#[test]
fn dashboard_follows_progress() {
    run(async {
        let app = app().await;
        let (profile, history) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        let current = history.current();
        let total = current.steps.len();
        let hs = head_start(&app.graph, &profile).expect("head start");

        let home = get(&app.router, "/", None).await;
        let text = home.text();
        assert!(
            text.contains(&format!("{} of {}", hs.covered, hs.total)),
            "{text}"
        );
        assert!(text.contains(&format!("0 of {total}")), "{text}");
        assert!(text.contains("steps done on path v1"));
        assert!(
            text.contains(&format!("Next step · 1 of {total}")),
            "{text}"
        );
        assert!(home.body.contains(r#"href="/path/steps/1/check""#));
        assert!(text.contains("Answer the check question"));

        submit(&app, "skill:5000", "0", "")
            .await
            .assert_redirect("/path/steps/1/check?result=correct");
        let log = vec![Evidence {
            version: 1,
            step: current.steps[0].key.clone(),
            outcome: Outcome::Correct,
        }];
        let states = derive_states(current, &profile, &log);
        let next = next_step(current, &states).expect("a next step");
        let n = current
            .steps
            .iter()
            .position(|s| s.key == next.key)
            .expect("in path")
            + 1;
        assert!(n > 1);
        let home = get(&app.router, "/", None).await;
        let text = home.text();
        assert!(text.contains(&format!("1 of {total}")), "{text}");
        assert!(
            text.contains(&format!("Next step · {n} of {total}")),
            "{text}"
        );
        assert!(text.contains(&next.title), "{text}");
    });
}

// REQ-16 edge cases: every step done, and a path with no steps.
#[test]
fn dashboard_all_done_and_empty() {
    run(async {
        let app = app().await;
        // Alex: goal Role "Gardening" has no graph node, so path v1 has no steps.
        let fields = vec![
            ("name", "Alex".to_string()),
            ("goal_kind", "role".into()),
            ("goal_text", "Gardening".into()),
        ];
        let created = post_form(&app.router, CREATE, &fields, None).await;
        let cookie = created.set_cookie().expect("cookie");
        let home = get(&app.router, "/", Some(&cookie)).await;
        assert_eq!(home.status, StatusCode::OK);
        assert!(
            home.text().contains("No steps yet. Add gaps."),
            "{}",
            home.text()
        );
        assert!(home.body.contains(r#"href="/gaps""#));
        let path = get(&app.router, "/path", Some(&cookie)).await;
        assert_eq!(path.status, StatusCode::OK);
        assert!(path.text().contains("No steps yet."));
        let bad = get(&app.router, "/path?step=3", Some(&cookie)).await;
        assert!(!bad.text().contains("That step is not on your path."));

        // Sam: answer only the steps that are not skipped.
        let (profile, history) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("exists");
        let states = derive_states(history.current(), &profile, &[]);
        let skipped = states
            .iter()
            .filter(|p| matches!(p.state, StepState::Skipped(_)))
            .count();
        assert!(skipped > 0);
        let steps = current_steps(&app).await;
        for ((key, answer, _), state) in steps.iter().zip(&states) {
            if matches!(state.state, StepState::Skipped(_)) {
                continue;
            }
            let choice = answer.unwrap_or(0).to_string();
            submit(&app, key, &choice, "").await;
        }
        let home = get(&app.router, "/", None).await;
        assert!(
            home.text().contains("Every step is done."),
            "{}",
            home.text()
        );
        let total = steps.len();
        let text = home.text();
        assert!(
            text.contains(&format!("{} of {total}", total - skipped)),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "{skipped} skipped steps you already know are not counted as done."
            )),
            "{text}"
        );
    });
}

// REQ-17: removing a gap creates v2; the diff lists kept, dropped and inserted steps and the
// completed steps carried over, and a done step stays done on the new version.
#[test]
fn version_diff_carries_progress() {
    run(async {
        let app = app().await;
        let only = get(&app.router, "/path/versions", None).await;
        assert_eq!(only.status, StatusCode::OK);
        assert!(only.text().contains("Only one version so far."));

        submit(&app, "skill:5000", "0", "")
            .await
            .assert_redirect("/path/steps/1/check?result=correct");
        let before = current_steps(&app).await.len();
        post(
            &app.router,
            REMOVE_GAP,
            &[("gap", "concept:ownership".into())],
            None,
        )
        .await
        .assert_redirect("/gaps?created=2");
        post(&app.router, ADD_GAP, &[("gap", "skill:52".into())], None)
            .await
            .assert_redirect("/gaps?created=3");

        let page = get(&app.router, "/path/versions?from=1&to=2", None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("Path v1 to v2"), "{text}");
        assert!(text.contains("1 completed steps carried over."), "{text}");
        assert!(
            text.contains(&format!("{} kept, 0 inserted, 1 dropped", before - 1)),
            "{text}"
        );
        assert!(text.contains("Ownership"), "{text}");
        assert!(
            page.body
                .contains(r#"href="/path/versions?from=2&amp;to=3""#)
        );

        // No parameters: the latest change, v2 to v3, with one inserted step.
        let latest = get(&app.router, "/path/versions", None).await;
        let text = latest.text();
        assert!(text.contains("Path v2 to v3"), "{text}");
        assert!(text.contains(&format!("{} kept, 1 inserted, 0 dropped", before - 1)));
        assert!(text.contains("Golang"), "{text}");

        // The step done in v1 is still done on the current version.
        let path = get(&app.router, "/path", None).await;
        assert!(path.text().contains("version 3"));
        let steps = current_steps(&app).await;
        let n = steps
            .iter()
            .position(|s| s.0 == "skill:5000")
            .expect("still on the path")
            + 1;
        assert!(
            path.text().contains(&format!("{n} · Done")),
            "{}",
            path.text()
        );
    });
}

// INV-4: bad `step`, `n`, `from`, `to` and result codes give 200 with a message.
#[test]
fn bad_parameters_show_a_message() {
    run(async {
        let app = app().await;
        for uri in ["/path?step=999", "/path?step=abc", "/path?step=0"] {
            let page = get(&app.router, uri, None).await;
            assert_eq!(page.status, StatusCode::OK, "{uri}");
            assert!(
                page.text().contains("That step is not on your path."),
                "{uri}"
            );
            assert!(page.text().contains("Step 1 of"), "{uri}");
        }
        for uri in [
            "/path/steps/0/check",
            "/path/steps/999/check",
            "/path/steps/abc/check",
        ] {
            let page = get(&app.router, uri, None).await;
            assert_eq!(page.status, StatusCode::OK, "{uri}");
            assert!(
                page.text().contains("That step is not on your path."),
                "{uri}"
            );
            assert!(page.text().contains("Offline mode"), "{uri}");
        }
        let page = get(&app.router, "/path/steps/1/check?result=bogus", None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.text().contains("That check result is not known."));
        // A result code with no stored answer shows no result card.
        let page = get(&app.router, "/path/steps/1/check?result=correct", None).await;
        assert!(!page.text().contains("Step 1 is done."));
        let page = get(
            &app.router,
            "/path/steps/1/check?error=%3Cb%3Ex%3C%2Fb%3E",
            None,
        )
        .await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(!page.body.contains("<b>x</b>"));

        post(&app.router, ADD_GAP, &[("gap", "skill:52".into())], None).await;
        for uri in [
            "/path/versions?from=9&to=2",
            "/path/versions?from=x",
            "/path/versions?to=7",
            "/path/versions?from=1&to=",
            "/path/versions?from=2&to=1",
            "/path/versions?from=2&to=2",
        ] {
            let page = get(&app.router, uri, None).await;
            assert_eq!(page.status, StatusCode::OK, "{uri}");
            let text = page.text();
            assert!(
                text.contains("Those versions are not on your path."),
                "{uri}"
            );
            assert!(text.contains("Path v1 to v2"), "{uri} {text}");
        }
    });
}

// The profile switcher returns to the page it was used on.
#[test]
fn switcher_returns_to_the_new_pages() {
    run(async {
        let app = app().await;
        for next in ["/", "/path", "/path/versions"] {
            let reply = post(
                &app.router,
                SELECT,
                &[("profile", "1".into()), ("next", next.into())],
                None,
            )
            .await;
            reply.assert_redirect(next);
        }
        let check = get(&app.router, "/path/steps/1/check", None).await;
        assert!(
            check
                .tag_with(r#"name="next""#)
                .contains(r#"value="/path""#)
        );
    });
}

// Internal failures in submit_check redirect to an alert instead of a 500 (story 7's
// `finish_action`).
#[test]
fn submit_check_failure_shows_an_alert() {
    run(async {
        let app = app().await;
        let url = format!("sqlite://{}", app.path.display());
        let pool = sqlx::SqlitePool::connect(&url).await.expect("connect");
        sqlx::query(
            "CREATE TRIGGER fail_evidence BEFORE INSERT ON evidence \
             BEGIN SELECT RAISE(ABORT, 'disk says no'); END",
        )
        .execute(&pool)
        .await
        .expect("trigger");
        pool.close().await;
        let reply = submit(&app, "skill:5000", "0", "").await;
        reply.assert_redirect("/path?error=server");
        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.text().contains("Something went wrong on the server."));
        assert!(evidence(&app).await.is_empty());
    });
}

// REQ-10: `/path` lists every step of the current version in step (prerequisite) order with
// its state, known steps marked skipped with the known skill; `?step=n` shows the step's
// title, known anchor, difference, kind badge, check question, cited nodes and link.
#[test]
fn path_map_and_step_content() {
    run(async {
        let app = app().await;
        let (profile, history) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("profile exists");
        let current = history.current();
        let states = derive_states(current, &profile, &[]);

        let map = get(&app.router, "/path", None).await;
        assert_eq!(map.status, StatusCode::OK);
        let text = map.text();
        let mut at = 0;
        for (i, step) in current.steps.iter().enumerate() {
            let label = format!("{} · ", i + 1);
            let found = text[at..]
                .find(&label)
                .unwrap_or_else(|| panic!("step {} missing in order: {text}", i + 1));
            at += found;
            let title = &text[at..];
            assert!(title.contains(&step.title), "{}", step.title);
        }
        let skipped = states
            .iter()
            .filter(|p| matches!(p.state, skillpath::progress::StepState::Skipped(_)))
            .count();
        assert!(skipped > 0, "Sam knows TypeScript, so some step is skipped");
        assert!(text.contains("You know this from TypeScript"), "{text}");
        let next = next_step(current, &states).expect("a next step");
        let next_n = current
            .steps
            .iter()
            .position(|s| s.key == next.key)
            .expect("on path")
            + 1;
        assert!(text.contains(&format!("{next_n} · Next")), "{text}");

        let (n, step) = current
            .steps
            .iter()
            .enumerate()
            .find(|(_, s)| s.concept.is_some() && s.anchor.is_some())
            .map(|(i, s)| (i + 1, s))
            .expect("a concept step with an anchor");
        let concept = step.concept.expect("concept");
        let page = get(&app.router, &format!("/path?step={n}"), None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        let anchor = &step.anchor.as_ref().expect("anchor").1;
        assert!(text.contains(&step.title), "{text}");
        assert!(text.contains(&format!("You know ({anchor})")), "{text}");
        assert!(
            text.contains(&concept.difference.replace('`', "")),
            "{text}"
        );
        let kind = match concept.kind {
            skillpath::transfer::GapKind::Transfers => "Transfers",
            skillpath::transfer::GapKind::FalseFriend => "False friend",
            skillpath::transfer::GapKind::New => "New",
        };
        assert!(text.contains(kind), "{text}");
        assert!(text.contains(&concept.question.replace('`', "")), "{text}");
        assert!(text.contains(&format!("concept:{}", concept.key)), "{text}");
        assert!(text.contains("skill:5000"), "{text}");
        assert!(page.body.contains(&format!(r#"href="{}""#, concept.link)));
        assert!(text.contains("source: graph"), "{text}");
        assert!(
            page.body
                .contains(&format!(r#"href="/path/steps/{n}/check""#))
        );
    });
}

// ---- Story 4: ClaudeTutor behind the Tutor trait, with scripted models and faults ----

/// An app whose tutor is a `ClaudeTutor` over `tutor`'s model.
async fn agent_app(tutor: ClaudeTutor) -> App {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("agent.db");
    let graph = graph();
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let db = Db::open(&url, &graph).await.expect("db opens");
    let state = AppState::with_tutor(db.clone(), graph.clone(), Arc::new(tutor), options());
    App {
        router: router(state),
        db,
        graph,
        _dir: dir,
        path,
    }
}

fn scripted(script: Vec<Result<Response, AgentError>>) -> (Arc<ScriptedModel>, ClaudeTutor) {
    let model = Arc::new(ScriptedModel::new(script));
    let tutor = ClaudeTutor::new(model.clone(), None);
    (model, tutor)
}

fn answers(json: &str) -> Result<Response, AgentError> {
    Ok(Response::text(json))
}

const NOTE: &str = r#"{"kind": "answer", "text": "You already ship TypeScript, so read Rust as the stricter sibling.", "cites": [5000, 999999]}"#;
const GRADED: &str =
    r#"{"kind": "answer", "text": "Right: you have used it.", "verdict": "sound"}"#;

// REQ-21, REQ-26: with the agent on, the step note is the agent's, badged `agent`, with its
// cites as chips; a cited id absent from the graph is flagged.
#[test]
fn agent_note_is_badged_agent() {
    run(async {
        let (model, tutor) = scripted(vec![answers(NOTE)]);
        let app = agent_app(tutor).await;
        let page = get(&app.router, "/path?step=1", None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("source: agent"), "{text}");
        assert!(text.contains("read Rust as the stricter sibling"), "{text}");
        assert!(text.contains("Rust skill:5000"), "{text}");
        assert!(
            text.contains("skill:999999 Not in the skill graph."),
            "{text}"
        );
        assert!(page.body.contains("Agent on"));
        assert_eq!(model.requests().len(), 1);
        // The same path version reuses the note with no call.
        let again = get(&app.router, "/", None).await;
        assert!(again.text().contains("source: agent"));
        assert_eq!(model.requests().len(), 1);
        assert_eq!(versions(&app, 1).await, 1);
    });
}

// REQ-24, REQ-29, INV-4: AGENT_FAULT=timeout shows the graph note with the timeout alert and
// the "Agent offline" chip on every page with notes, status 200, and makes no call.
#[test]
fn timeout_fault_shows_the_graph_with_an_alert() {
    run(async {
        let model = Arc::new(ScriptedModel::new(vec![]));
        let app = agent_app(ClaudeTutor::new(model.clone(), Some(Fault::Timeout))).await;
        for uri in ["/", "/path?step=2", "/path/steps/2/check"] {
            let page = get(&app.router, uri, None).await;
            assert_eq!(page.status, StatusCode::OK, "{uri}");
            let text = page.text();
            assert!(
                text.contains(
                    "The agent did not answer in 20 s. Showing the graph answer instead."
                ),
                "{uri} {text}"
            );
            assert!(
                page.tag_with("The agent did not answer")
                    .contains(r#"role="status""#)
            );
            assert!(text.contains("source: graph"), "{uri}");
            assert!(text.contains("Agent offline"), "{uri}");
            assert!(!text.contains("Agent on"), "{uri}");
        }
        assert!(model.requests().is_empty());
    });
}

// REQ-25, REQ-29: AGENT_FAULT=badjson runs one repair call, then shows the graph note with
// the could-not-read line and no alert.
#[test]
fn badjson_fault_shows_the_could_not_read_line() {
    run(async {
        let model = Arc::new(ScriptedModel::new(vec![]));
        let app = agent_app(ClaudeTutor::new(model.clone(), Some(Fault::BadJson))).await;
        let page = get(&app.router, "/path?step=2", None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(
            text.contains("The agent reply could not be read, even after one retry."),
            "{text}"
        );
        assert!(!text.contains("The agent did not answer"));
        assert!(
            !page
                .tag_with("could not be read")
                .contains(r#"role="status""#)
        );
        assert!(text.contains("source: graph"));
        // The fault replaces the model: the scripted one is never called.
        assert!(model.requests().is_empty());
    });
}

// REQ-27: a good note on v1, a gap edit to v2, then a 429: the cached note labelled `cache`
// with its path version; with no cache the graph note says the agent is offline.
#[test]
fn rate_limit_serves_the_cached_note() {
    run(async {
        let (model, tutor) = scripted(vec![answers(NOTE)]);
        let app = agent_app(tutor).await;
        let first = get(&app.router, "/path?step=1", None).await;
        assert!(first.text().contains("source: agent"));
        let remove = post(
            &app.router,
            REMOVE_GAP,
            &[("gap", "concept:ownership".into())],
            None,
        )
        .await;
        remove.assert_redirect("/gaps?created=2");
        // The tool round and its single-call fallback are both rate limited.
        model.push(Err(AgentError::RateLimited));
        model.push(Err(AgentError::RateLimited));
        let page = get(&app.router, "/path?step=1", None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("source: cache"), "{text}");
        assert!(text.contains("from path v1,"), "{text}");
        assert!(text.contains("ago"), "{text}");
        assert!(text.contains("read Rust as the stricter sibling"), "{text}");
        // Another step has no cached note: graph answer and the offline notice.
        let other = get(&app.router, "/path?step=2", None).await;
        let text = other.text();
        assert!(
            text.contains("Agent offline, showing the graph path."),
            "{text}"
        );
        assert!(text.contains("source: graph"), "{text}");
    });
}

// REQ-22, REQ-28: an explanation is graded by the agent; when grading fails the answer is
// stored with its MC outcome (step Done), pending review with Retry grading; a plain-form
// retry grades it and redirects back to the check page.
#[test]
fn failed_grading_is_pending_and_retry_grades_it() {
    run(async {
        let (model, tutor) = scripted(vec![
            Err(AgentError::Upstream("status 529".into())),
            Err(AgentError::Upstream("status 529".into())),
        ]);
        let app = agent_app(tutor).await;
        let reply = submit(&app, "skill:5000", "0", "I wrote a CLI in it").await;
        reply.assert_redirect("/path/steps/1/check?result=correct");
        let rows = evidence(&app).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].evidence.outcome, Outcome::Correct);
        assert_eq!(rows[0].note.as_deref(), Some("I wrote a CLI in it"));
        assert!(rows[0].feedback.is_some());
        let page = follow(&app, &reply, None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("Correct source: graph"), "{text}");
        assert!(text.contains("Step 1 is done."), "{text}");
        assert!(text.contains("Pending review"), "{text}");
        assert!(
            text.contains("Your answer is stored and is not lost."),
            "{text}"
        );
        assert!(text.contains("Retry grading"), "{text}");
        assert!(
            page.body
                .contains(r#"<form action="/api/retry_review" method="post""#)
        );
        let id = rows[0].id;
        assert!(
            page.tag_with(r#"name="evidence""#)
                .contains(&format!(r#"value="{id}""#))
        );
        let path = get(&app.router, "/path?step=1", None).await;
        assert!(path.text().contains("1 · Done"));

        model.push(answers(GRADED));
        let retry = post(
            &app.router,
            RETRY_REVIEW,
            &[("evidence", id.to_string())],
            None,
        )
        .await;
        retry.assert_redirect("/path/steps/1/check?result=correct");
        let page = follow(&app, &retry, None).await;
        let text = page.text();
        assert!(text.contains("Sound source: agent"), "{text}");
        assert!(text.contains("Right: you have used it."), "{text}");
        assert!(!text.contains("Pending review"), "{text}");
        assert_eq!(evidence(&app).await.len(), 1);
        let reviews = app.db.load_reviews(1).await.expect("reviews");
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[&id].verdict.as_deref(), Some("sound"));
        let url = format!("sqlite://{}", app.path.display());
        let pool = sqlx::SqlitePool::connect(&url).await.expect("connect");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reviews")
            .fetch_one(&pool)
            .await
            .expect("count");
        assert_eq!(count, 2, "a retry inserts a new review row");
        pool.close().await;
    });
}

// REQ-22: with the agent answering, an explanation is graded straight away.
#[test]
fn explanation_is_graded_by_the_agent() {
    run(async {
        let (_, tutor) = scripted(vec![answers(GRADED)]);
        let app = agent_app(tutor).await;
        let reply = submit(&app, "skill:5000", "0", "Used it at work").await;
        reply.assert_redirect("/path/steps/1/check?result=correct");
        let page = follow(&app, &reply, None).await;
        let text = page.text();
        assert!(text.contains("Sound source: agent"), "{text}");
        assert!(!text.contains("Pending review"));
    });
}

// REQ-28: Retry grading with an unknown id, a malformed id or another profile's answer stores
// nothing and shows the invalid alert.
#[test]
fn retry_review_rejects_bad_ids() {
    run(async {
        let (_, tutor) = scripted(vec![]);
        let app = agent_app(tutor).await;
        let first = submit(&app, "skill:5000", "0", "mine").await;
        assert!(first.location().contains("result=correct"));
        let theirs = evidence(&app).await[0].id;
        let create = post_form(
            &app.router,
            CREATE,
            &[
                ("name", "Alex".into()),
                ("goal_kind", "stack".into()),
                ("goal_skill", "5000".into()),
            ],
            None,
        )
        .await;
        let alex = create.set_cookie().expect("cookie");
        let before = app.db.load_reviews(1).await.expect("reviews").len();
        for (value, cookie) in [
            ("999", None),
            ("abc", None),
            ("", None),
            (theirs.to_string().as_str(), Some(alex.as_str())),
        ] {
            let reply = post(
                &app.router,
                RETRY_REVIEW,
                &[("evidence", value.to_string())],
                cookie,
            )
            .await;
            reply.assert_redirect("/path?error=invalid");
        }
        assert_eq!(app.db.load_reviews(1).await.expect("reviews").len(), before);
    });
}

// REQ-49, REQ-26, INV-1: a Project goal with the agent on shows "Skills for your goal": graph
// skills not yet gaps or known, each with an add_gap form; an unknown id flagged with no
// control. Nothing changes until a button is pressed; pressing one creates a version.
#[test]
fn goal_card_offers_graph_skills() {
    run(async {
        let (model, tutor) = scripted(vec![answers(
            r#"{"kind": "proposal", "text": "These.", "add": [5000, 52, 26, 999999], "remove": []}"#,
        )]);
        let app = agent_app(tutor).await;
        let save = post_form(
            &app.router,
            SAVE,
            &sam_form(&[
                ("goal_kind", "project"),
                ("goal_text", "Rust web API with axum"),
            ]),
            None,
        )
        .await;
        assert!(save.location().starts_with("/profile?saved=1"));
        let count = versions(&app, 1).await;
        let (profile_before, _) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("profile");

        let page = get(&app.router, "/gaps", None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("Skills for your goal"), "{text}");
        assert!(text.contains("source: agent"), "{text}");
        for id in ["5000", "52"] {
            assert!(
                page.body.contains(&format!(
                    r#"<input type="hidden" name="gap" value="skill:{id}""#
                )),
                "{id}"
            );
        }
        assert!(
            !page
                .body
                .contains(r#"<input type="hidden" name="gap" value="skill:26""#)
        );
        assert!(
            text.contains("skill:999999 Not in the skill graph."),
            "{text}"
        );
        assert!(!page.body.contains(r#"value="skill:999999""#));
        assert_eq!(model.requests().len(), 1);
        let (profile_after, _) = app
            .db
            .load_profile(&app.graph, 1)
            .await
            .expect("load")
            .expect("profile");
        assert_eq!(profile_before, profile_after);
        assert_eq!(versions(&app, 1).await, count);

        let add = post(&app.router, ADD_GAP, &[("gap", "skill:5000".into())], None).await;
        add.assert_redirect(&format!("/gaps?created={}", count + 1));
        assert_eq!(versions(&app, 1).await, count + 1);
        // The cached suggestion is reused; Rust is a gap now, so it is no longer offered.
        let page = follow(&app, &add, None).await;
        assert!(page.body.contains(r#"aria-label="Add Golang as gap""#));
        assert!(!page.body.contains(r#"aria-label="Add Rust as gap""#));
        assert_eq!(model.requests().len(), 1);
    });
}

// REQ-49: agent failure on a goal: the card shows the notice and the graph add form works.
#[test]
fn goal_card_degrades_with_a_notice() {
    run(async {
        let model = Arc::new(ScriptedModel::new(vec![]));
        let app = agent_app(ClaudeTutor::new(model, Some(Fault::Timeout))).await;
        post_form(
            &app.router,
            SAVE,
            &sam_form(&[
                ("goal_kind", "project"),
                ("goal_text", "Rust web API with axum"),
            ]),
            None,
        )
        .await;
        let page = get(&app.router, "/gaps", None).await;
        assert_eq!(page.status, StatusCode::OK);
        let text = page.text();
        assert!(text.contains("Skills for your goal"), "{text}");
        assert!(text.contains("The agent did not answer in 20 s."), "{text}");
        assert!(
            page.body
                .contains(r#"<form action="/api/add_gap" method="post""#)
        );
    });
}

// REQ-19: offline (no key, no fault) there is no goal card, no agent alert, and the chip
// says "Offline mode", exactly as in story 3.
#[test]
fn offline_shows_no_agent_parts() {
    run(async {
        let app = app().await;
        post_form(
            &app.router,
            SAVE,
            &sam_form(&[
                ("goal_kind", "project"),
                ("goal_text", "Rust web API with axum"),
            ]),
            None,
        )
        .await;
        let gaps = get(&app.router, "/gaps", None).await;
        assert!(!gaps.text().contains("Skills for your goal"));
        assert!(gaps.text().contains("Offline mode"));
        assert!(!gaps.text().contains("Agent offline"));
    });
}
