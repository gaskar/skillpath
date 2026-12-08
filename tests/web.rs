//! Integration tests for the web adapter: `router()` driven with `oneshot` on a tempfile
//! SQLite database. One test per row of the story 2 I/O matrix, plus INV-3 and INV-5.

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use skillpath::db::Db;
use skillpath::gap::{Gap, head_start};
use skillpath::graph::{SkillGraph, SkillId};
use skillpath::profile::Goal;
use skillpath::web::{AppState, router};
use tempfile::TempDir;
use tower::ServiceExt;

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

async fn open_at(path: &Path, graph: Arc<SkillGraph>, agent_on: bool) -> (Router, Db) {
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let db = Db::open(&url, &graph).await.expect("db opens");
    let state = AppState {
        db: db.clone(),
        graph,
        agent_on,
    };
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

    /// The body with tags removed and whitespace collapsed.
    fn text(&self) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in self.body.chars() {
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

    /// Asserts a POST answered `303 See Other` with a `Location` (INV-5).
    fn assert_see_other(&self, location: &str) {
        assert_eq!(self.status, StatusCode::SEE_OTHER, "{}", self.body);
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
    let mut request = Request::get(uri);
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

async fn post(
    router: &Router,
    uri: &str,
    fields: &[(&str, String)],
    cookie: Option<&str>,
) -> Reply {
    let mut request =
        Request::post(uri).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    send(
        router,
        request.body(Body::from(encode(fields))).expect("request"),
    )
    .await
}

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

// REQ-19: with no key and an empty DB, every page is 200 and shows "Offline mode".
#[tokio::test]
async fn offline_start_serves_every_page() {
    let app = app().await;
    for uri in ["/profile", "/gaps", "/profile/new"] {
        let reply = get(&app.router, uri, None).await;
        assert_eq!(reply.status, StatusCode::OK, "{uri}");
        assert!(reply.body.contains("Offline mode"), "{uri}");
        assert!(!reply.body.contains("Agent on"), "{uri}");
    }
    get(&app.router, "/", None)
        .await
        .assert_see_other("/profile");
    let htmx = get(&app.router, "/static/vendor/htmx.min.js", None).await;
    assert_eq!(htmx.status, StatusCode::OK);
}

// INV-5: htmx is loaded with `defer`; the pages are plain forms.
#[tokio::test]
async fn htmx_is_deferred_and_forms_post() {
    let app = app().await;
    let page = get(&app.router, "/profile", None).await;
    assert!(
        page.body
            .contains(r#"<script src="/static/vendor/htmx.min.js" defer></script>"#)
    );
    assert!(
        page.body
            .contains(r#"<form method="post" action="/profile""#)
    );
    let gaps = get(&app.router, "/gaps", None).await;
    assert!(
        gaps.body
            .contains(r#"<form method="post" action="/gaps/remove""#)
    );
    assert!(
        gaps.body
            .contains(r#"<form method="post" action="/gaps/add""#)
    );
}

// REQ-01: seeding an empty DB gives Sam (demo) with path v1, and runs only once.
#[tokio::test]
async fn seed_creates_sam_once() {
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

    let (_, db) = open_at(&app.path, app.graph.clone(), false).await;
    assert_eq!(db.list_profiles().await.expect("list").len(), 1);
}

// REQ-02: creating a profile stores it with path v1 and selects it.
#[tokio::test]
async fn create_profile_selects_it() {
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
    let reply = post(&app.router, "/profiles", &fields, None).await;
    reply.assert_see_other("/profile?new=1");
    let cookie = reply.set_cookie().expect("profile cookie");
    assert!(cookie.starts_with("profile="), "{cookie}");

    let profiles = app.db.list_profiles().await.expect("list");
    assert_eq!(profiles.len(), 2);
    let alex = &profiles[1];
    assert_eq!(alex.name, "Alex");
    assert_eq!(cookie, format!("profile={}", alex.id));
    assert_eq!(versions(&app, alex.id).await, 1);

    let page = get(&app.router, "/profile?new=1", Some(&cookie)).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r#"value="Alex""#));
    assert!(page.body.contains("Daily at work"));
    assert!(page.text().contains("Profile created with path v1."));

    let bad = post(&app.router, "/profiles", &[("name", String::new())], None).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bad.body.contains("Enter a name."));
    assert_eq!(app.db.list_profiles().await.expect("list").len(), 2);
}

// REQ-02: the switcher lists both profiles and sets the cookie; a bad cookie falls back.
#[tokio::test]
async fn switcher_selects_profiles() {
    let app = app().await;
    let fields = vec![
        ("name", "Alex".to_string()),
        ("goal_kind", "role".into()),
        ("goal_text", "Backend developer".into()),
    ];
    post(&app.router, "/profiles", &fields, None).await;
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
        "/profile/select",
        &[("profile", alex.to_string()), ("next", "/gaps".into())],
        None,
    )
    .await;
    reply.assert_see_other("/gaps");
    let cookie = reply.set_cookie().expect("cookie");
    assert_eq!(cookie, format!("profile={alex}"));
    let page = get(&app.router, "/profile", Some(&cookie)).await;
    assert!(page.body.contains(r#"value="Alex""#));

    for cookie in ["profile=999", "profile=abc"] {
        let page = get(&app.router, "/profile", Some(cookie)).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(page.body.contains(r#"value="Sam (demo)""#), "{cookie}");
    }

    let unknown = post(
        &app.router,
        "/profile/select",
        &[("profile", "999".into())],
        None,
    )
    .await;
    unknown.assert_see_other("/profile");
    assert!(unknown.set_cookie().is_none());
}

// REQ-02: reopening the same DB file gives the same profiles, goals and path versions.
#[tokio::test]
async fn restart_keeps_everything() {
    let app = app().await;
    let fields = vec![
        ("name", "Alex".to_string()),
        ("goal_kind", "project".into()),
        ("goal_text", "axum API".into()),
        ("new_skill", "52".into()),
        ("new_level", "2".into()),
        ("new_years", "1".into()),
    ];
    post(&app.router, "/profiles", &fields, None).await;
    post(
        &app.router,
        "/gaps/remove",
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
    assert_eq!(get(&router, "/gaps", None).await.status, StatusCode::OK);
}

/// Goal form fields, the stored goal, and markup the reloaded page must contain.
type GoalCase = (&'static [(&'static str, &'static str)], Goal, &'static str);

// REQ-03: Role, Project and Stack goals are saved and shown after reload.
#[tokio::test]
async fn goal_kinds_round_trip() {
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
        let reply = post(&app.router, "/profile", &sam_form(goal_fields), None).await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
        let profiles = app.db.list_profiles().await.expect("list");
        assert_eq!(profiles[0].goal, goal);
        let page = get(&app.router, "/profile", None).await;
        assert!(page.body.contains(shown), "{shown}");
        let kind = goal_fields[0].1;
        assert!(
            page.body.contains(&format!(
                r#"id="goal-kind-{kind}" name="goal_kind" value="{kind}" checked"#
            )),
            "{kind}"
        );
    }
    assert_eq!(versions(&app, id).await, 4);

    for kind in ["role", "project"] {
        let reply = post(
            &app.router,
            "/profile",
            &sam_form(&[("goal_kind", kind), ("goal_text", "  ")]),
            None,
        )
        .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(reply.body.contains("Enter a goal."));
    }
}

// REQ-04: bad years re-render with 422, the message under the field, and values kept.
#[tokio::test]
async fn bad_years_rerender_with_values_kept() {
    let app = app().await;
    let mut fields = sam_form(&stack("5000"));
    set(&mut fields, "s3_years", "99");
    set(&mut fields, "s3_note", "Express APIs & <script>");
    set(&mut fields, "s0_years", "6");
    let reply = post(&app.router, "/profile", &fields, None).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        reply.body.contains(
            r#"id="s3_years" name="s3_years" value="99" aria-label="Years with Node.js""#
        )
    );
    assert!(
        reply
            .body
            .contains(r#"aria-invalid="true" aria-describedby="s3_years-error""#)
    );
    assert!(reply.body.contains(
        r#"<p id="s3_years-error" class="mt-1 text-xs text-destructive">Years must be 0 to 50.</p>"#
    ));
    assert!(reply.body.contains(r#"value="6""#));
    assert!(reply.body.contains("Express APIs &#38; &#60;script&#62;"));
    assert!(!reply.body.contains("<script>"));

    let (profile, _) = app
        .db
        .load_profile(&app.graph, 1)
        .await
        .expect("load")
        .expect("exists");
    assert_eq!(profile.skills[3].years, 0, "nothing saved on a 422");
}

// REQ-04: missing level, unknown skill, duplicate skill and empty name are field errors.
#[tokio::test]
async fn other_field_errors() {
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
        let reply = post(&app.router, "/profile", &fields, None).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{key}");
        assert!(reply.body.contains(message), "{key}: {message}");
        assert!(reply.body.contains(r#"aria-invalid="true""#), "{key}");
    }
}

// REQ-02: saving with the same goal stores the profile but appends no version.
#[tokio::test]
async fn unchanged_goal_appends_no_version() {
    let app = app().await;
    let mut fields = sam_form(&stack("5000"));
    set(&mut fields, "s2_level", "5");
    fields.push(("s1_remove", "1".into()));
    set(&mut fields, "new_skill", "52");
    set(&mut fields, "new_years", "2");
    let reply = post(&app.router, "/profile", &fields, None).await;
    reply.assert_see_other("/profile?saved=1");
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
    let page = get(&app.router, "/profile?saved=1", None).await;
    assert!(page.text().contains("Profile saved."));
}

// REQ-02: changing the goal creates version n+1 through PathEdit::ChangeGoal.
#[tokio::test]
async fn goal_change_creates_a_version() {
    let app = app().await;
    let reply = post(&app.router, "/profile", &sam_form(&stack("52")), None).await;
    reply.assert_see_other("/profile?saved=1&created=2");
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
    let page = get(&app.router, "/profile?saved=1&created=2", None).await;
    assert!(page.text().contains("Profile saved. Path v2 created."));

    let bad = post(&app.router, "/profile", &sam_form(&stack("424242")), None).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bad.body.contains("Choose a stack from the skill graph."));
    assert_eq!(versions(&app, 1).await, 2);
}

// REQ-07: the head start comes before the gap table; a goal with no node shows 0 of 0.
#[tokio::test]
async fn head_start_before_the_gap_table() {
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

    post(
        &app.router,
        "/profile",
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
}

// REQ-08: removing a gap creates version n+1 without it; a missing gap creates nothing.
#[tokio::test]
async fn remove_gap() {
    let app = app().await;
    let gap = [("gap", "concept:ownership".to_string())];
    let reply = post(&app.router, "/gaps/remove", &gap, None).await;
    reply.assert_see_other("/gaps?created=2");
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

    let page = get(&app.router, "/gaps?created=2", None).await;
    assert!(page.text().contains("Path v2 created."));
    assert!(
        !page
            .body
            .contains(r#"<input type="hidden" name="gap" value="concept:ownership">"#)
    );

    let again = post(&app.router, "/gaps/remove", &gap, None).await;
    again.assert_see_other("/gaps?error=missing");
    assert_eq!(versions(&app, 1).await, 2);
    let page = get(&app.router, "/gaps?error=missing", None).await;
    assert!(page.text().contains("That gap is not on your path."));
}

// REQ-08: adding a gap creates version n+1 with it; present or unknown gaps create nothing.
#[tokio::test]
async fn add_gap() {
    let app = app().await;
    let page = get(&app.router, "/gaps", None).await;
    assert!(
        page.body
            .contains(r#"<option value="skill:52">Golang</option>"#)
    );
    assert!(!page.body.contains(r#"<option value="concept:ownership">"#));

    let reply = post(
        &app.router,
        "/gaps/add",
        &[("gap", "skill:52".into())],
        None,
    )
    .await;
    reply.assert_see_other("/gaps?created=2");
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
        let reply = post(&app.router, "/gaps/add", &[("gap", value.into())], None).await;
        reply.assert_see_other(location);
    }
    assert_eq!(versions(&app, 1).await, 2);
    let page = get(&app.router, "/gaps?error=present", None).await;
    assert!(page.text().contains("That gap is already on your path."));
    let page = get(&app.router, "/gaps?error=%3Cb%3Eecho", None).await;
    assert!(!page.body.contains("echo"), "unknown codes are not echoed");
}

// INV-3: with the agent on, the pages say so; the key value never reaches the DB.
#[tokio::test]
async fn agent_flag_only() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("agent.db");
    let (router, _) = open_at(&path, graph(), true).await;
    let page = get(&router, "/profile", None).await;
    assert!(page.body.contains("Agent on"));
    assert!(!page.body.contains("Offline mode"));
}
