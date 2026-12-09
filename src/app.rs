//! The Leptos app: the HTML shell, the router and the app shell (sidebar and top bar).

use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::components::{Route, Router, Routes};
use leptos_router::{SsrMode, path};

use crate::ui::{Button, ButtonSize, ButtonVariant, Icon, Sheet};
use crate::web::chat::{
    AcceptProposal, AnswerQuiz, ChatStream, CommandDialog, PalettePage, RecheckProposal,
    RejectProposal, RetryMessage, SendMessage, TutorSlot, chat_thread,
};
use crate::web::check::{CheckPage, RetryReview, SubmitCheck};
use crate::web::gaps::{AddGap, GapsPage, RemoveGap};
use crate::web::home::HomePage;
use crate::web::path::PathPage;
use crate::web::profile::{CreateProfile, NewProfilePage, ProfilePage, SaveProfile, SelectProfile};
use crate::web::versions::VersionsPage;
use crate::web::{ShellData, agent_online, get_shell};

/// The HTML document around the app, rendered on the server.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body class="min-h-screen antialiased">
                <App/>
            </body>
        </html>
    }
}

/// The state-changing server functions, shared so every page refetches its data when
/// any of them completes.
#[derive(Clone, Copy)]
pub struct Actions {
    pub save: ServerAction<SaveProfile>,
    pub create: ServerAction<CreateProfile>,
    pub select: ServerAction<SelectProfile>,
    pub add_gap: ServerAction<AddGap>,
    pub remove_gap: ServerAction<RemoveGap>,
    pub submit_check: ServerAction<SubmitCheck>,
    pub retry_review: ServerAction<RetryReview>,
    pub send_message: ServerAction<SendMessage>,
    pub accept_proposal: ServerAction<AcceptProposal>,
    pub reject_proposal: ServerAction<RejectProposal>,
    pub recheck_proposal: ServerAction<RecheckProposal>,
    pub answer_quiz: ServerAction<AnswerQuiz>,
    pub retry_message: ServerAction<RetryMessage>,
}

impl Actions {
    fn new() -> Actions {
        Actions {
            save: ServerAction::new(),
            create: ServerAction::new(),
            select: ServerAction::new(),
            add_gap: ServerAction::new(),
            remove_gap: ServerAction::new(),
            submit_check: ServerAction::new(),
            retry_review: ServerAction::new(),
            send_message: ServerAction::new(),
            accept_proposal: ServerAction::new(),
            reject_proposal: ServerAction::new(),
            recheck_proposal: ServerAction::new(),
            answer_quiz: ServerAction::new(),
            retry_message: ServerAction::new(),
        }
    }

    /// Changes whenever any action completes.
    pub fn version(&self) -> usize {
        self.save.version().get()
            + self.create.version().get()
            + self.select.version().get()
            + self.add_gap.version().get()
            + self.remove_gap.version().get()
            + self.submit_check.version().get()
            + self.retry_review.version().get()
            + self.send_message.version().get()
            + self.accept_proposal.version().get()
            + self.reject_proposal.version().get()
            + self.recheck_proposal.version().get()
            + self.answer_quiz.version().get()
            + self.retry_message.version().get()
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_context(Actions::new());
    view! {
        <Stylesheet id="leptos" href="/pkg/skillpath.css"/>
        <Router>
            <Routes fallback=NotFound>
                <Route path=path!("/") view=HomePage ssr=SsrMode::InOrder/>
                <Route path=path!("/path") view=PathPage ssr=SsrMode::InOrder/>
                <Route path=path!("/path/steps/:n/check") view=CheckPage ssr=SsrMode::InOrder/>
                <Route path=path!("/path/versions") view=VersionsPage ssr=SsrMode::Async/>
                <Route path=path!("/profile") view=ProfilePage ssr=SsrMode::Async/>
                <Route path=path!("/profile/new") view=NewProfilePage ssr=SsrMode::Async/>
                <Route path=path!("/gaps") view=GapsPage ssr=SsrMode::Async/>
                <Route path=path!("/palette") view=PalettePage ssr=SsrMode::Async/>
            </Routes>
        </Router>
    }
}

#[component]
fn NotFound() -> impl IntoView {
    view! {
        <Title text="Not found - skillpath"/>
        <main class="mx-auto w-full max-w-xl p-8">
            <h1 class="text-2xl font-semibold tracking-tight">"Page not found"</h1>
            <p class="mt-4">
                <a href="/profile" class="text-sm font-medium text-primary underline-offset-4 hover:underline">
                    "Back to your profile"
                </a>
            </p>
        </main>
    }
}

/// Which sidebar entry is current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Home,
    Path,
    Versions,
    Profile,
    NewProfile,
    Gaps,
    Palette,
}

impl Nav {
    /// Where the profile switcher returns to from this page. A step check returns to the
    /// path, since the other profile's path may not have that step.
    pub fn switch_target(self) -> &'static str {
        match self {
            Nav::Home => "/",
            Nav::Path => "/path",
            Nav::Versions => "/path/versions",
            Nav::Gaps => "/gaps",
            Nav::Palette => "/",
            Nav::Profile | Nav::NewProfile => "/profile",
        }
    }
}

/// The app shell: sidebar (switcher, nav, mode badge), top bar with search, a status chip
/// slot and the Tutor toggle, the page content, and the Tutor panel: a right column from
/// `xl`, a Sheet below it.
#[component]
pub fn Shell(nav: Nav, title: &'static str, children: Children) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let data = Resource::new(move || actions.version(), |_| get_shell());
    let stream = ChatStream::new();
    provide_context(stream);
    let query = leptos_router::hooks::use_query_map();
    let thread = Resource::new(
        move || {
            let q = query.get();
            (
                actions.version() + stream.bump.get(),
                q.get("step"),
                q.get("tutor"),
                q.get("say"),
            )
        },
        |(_, step, tutor, say)| chat_thread(step, tutor, say),
    );
    // A message stored with `stream=1` comes back as its id: read the reply over SSE.
    Effect::new(move |_| {
        if let Some(Ok(Some(_id))) = actions.send_message.value().get() {
            #[cfg(feature = "hydrate")]
            crate::web::chat::open_stream(_id, stream);
            actions.send_message.value().set(None);
        }
    });
    let palette = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    {
        let handle = window_event_listener(leptos::ev::keydown, move |e| {
            if (e.meta_key() || e.ctrl_key()) && e.key().eq_ignore_ascii_case("k") {
                e.prevent_default();
                palette.set(true);
            }
        });
        on_cleanup(move || handle.remove());
    }
    let sidebar = move |data: ShellData| view! { <Sidebar data=data nav=nav/> };
    view! {
        <Title text=format!("{title} - skillpath")/>
        <a
            href="#main"
            class="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-50 focus:rounded-md focus:bg-background focus:px-3 focus:py-2 focus:text-sm focus:shadow"
        >
            "Skip to content"
        </a>
        <div class="grid min-h-screen grid-cols-1 lg:grid-cols-[240px_minmax(0,1fr)] xl:grid-cols-[240px_minmax(0,1fr)_380px]">
            <aside class="hidden border-r bg-sidebar text-sidebar-foreground lg:sticky lg:top-0 lg:flex lg:h-screen lg:flex-col lg:overflow-y-auto">
                <div class="flex h-14 shrink-0 items-center gap-2 px-4">
                    <Logo/>
                </div>
                <Suspense fallback=|| ()>
                    {move || Suspend::new(async move { data.await.ok().map(sidebar) })}
                </Suspense>
            </aside>
            <div class="min-w-0">
                <header class="sticky top-0 z-10 flex h-14 items-center gap-3 border-b bg-background/95 px-4 lg:px-6">
                    <Sheet label="Menu">
                        <Suspense fallback=|| ()>
                            {move || Suspend::new(async move { data.await.ok().map(sidebar) })}
                        </Suspense>
                    </Sheet>
                    <span class="lg:hidden">
                        <Logo/>
                    </span>
                    <Suspense fallback=|| ()>
                        {move || Suspend::new(async move {
                            data.await
                                .ok()
                                .map(|d| {
                                    view! {
                                        <nav aria-label="Breadcrumb" class="hidden text-sm text-muted-foreground md:block">
                                            <span>{d.name}</span>
                                            " "
                                            <span class="text-muted-foreground/60">"/"</span>
                                            " "
                                            <span class="font-medium text-foreground">{title}</span>
                                        </nav>
                                        <div class="ml-auto flex items-center gap-2" data-slot="status-chips">
                                            <span class="hidden sm:inline-flex">
                                                <ModeChip agent_on=d.agent_on agent_offline=d.agent_offline agent_backend=d.agent_backend/>
                                            </span>
                                        </div>
                                    }
                                })
                        })}
                    </Suspense>
                    <a
                        href="/palette"
                        class="inline-flex h-9 max-lg:h-11 items-center gap-2 rounded-md border px-2.5 text-sm text-muted-foreground hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        aria-label="Search and commands"
                    >
                        <Icon name="search"/>
                        <span class="hidden md:inline">"Search"</span>
                        <kbd class="hidden rounded border px-1 font-mono text-[10px] md:inline">"⌘K"</kbd>
                    </a>
                    // Room for the Tutor toggle, which is fixed over this corner below `xl`.
                    <span class="size-9 max-lg:size-11 shrink-0 xl:hidden" aria-hidden="true"></span>
                </header>
                <main id="main" class="mx-auto w-full max-w-3xl p-4 lg:p-8">
                    {children()}
                </main>
            </div>
            <TutorSlot thread=thread/>
        </div>
        <CommandDialog open=palette/>
    }
    .into_any()
}

#[component]
fn Logo() -> impl IntoView {
    view! {
        <a href="/" class="inline-flex items-center max-lg:min-h-11 text-base font-bold tracking-tight text-foreground">
            "skill"
            <span class="text-primary">"path"</span>
        </a>
    }
}

/// The top-bar chip: "Offline mode" with no agent, "Agent online, <backend>" while it
/// answers, "Agent offline" after a failed call or with an injected fault (REQ-24).
#[component]
fn ModeChip(agent_on: bool, agent_offline: bool, agent_backend: Option<String>) -> impl IntoView {
    let (dot, label, tone) = if agent_offline {
        (
            "size-2 rounded-full bg-warning",
            "Agent offline".to_string(),
            "border-warning/50 text-warning",
        )
    } else if agent_on {
        (
            "size-2 rounded-full bg-success",
            agent_online(agent_backend.as_deref()),
            "",
        )
    } else {
        (
            "size-2 rounded-full bg-muted-foreground",
            "Offline mode".to_string(),
            "",
        )
    };
    view! {
        <span class=format!("inline-flex items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-0.5 text-xs font-medium {tone}")>
            <span class=dot aria-hidden="true"></span>
            {label}
        </span>
    }
}

const NAV_LINK: &str = "flex h-8 max-lg:h-11 w-full items-center gap-2 rounded-md px-2 text-sm hover:bg-sidebar-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
const NAV_LINK_CURRENT: &str = "flex h-8 max-lg:h-11 w-full items-center gap-2 rounded-md px-2 text-sm hover:bg-sidebar-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring bg-sidebar-accent font-medium text-foreground";

/// The sidebar body, shared by the desktop sidebar and the phone sheet.
#[component]
fn Sidebar(data: ShellData, nav: Nav) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let next = nav.switch_target();
    let link = |current: bool| if current { NAV_LINK_CURRENT } else { NAV_LINK };
    let aria = |current: bool| current.then_some("page");
    let options = data
        .profiles
        .into_iter()
        .map(|p| view! { <option value=p.id.to_string() selected=p.selected>{p.name}</option> })
        .collect_view();
    let mode = if data.agent_offline {
        view! {
            <div class="flex items-center gap-2 font-medium text-warning">
                <span class="size-2 rounded-full bg-warning" aria-hidden="true"></span>
                "Agent offline"
            </div>
            <p class="mt-1 text-[11px] text-muted-foreground">
                "Notes and grades come from the skill graph until the agent answers again."
            </p>
        }
        .into_any()
    } else if data.agent_on {
        view! {
            <div class="flex items-center gap-2 font-medium text-foreground">
                <span class="size-2 rounded-full bg-success" aria-hidden="true"></span>
                {agent_online(data.agent_backend.as_deref())}
            </div>
            <p class="mt-1 text-[11px] text-muted-foreground">"An agent backend was set at startup."</p>
        }
        .into_any()
    } else {
        view! {
            <div class="flex items-center gap-2 font-medium text-foreground">
                <span class="size-2 rounded-full bg-muted-foreground" aria-hidden="true"></span>
                "Offline mode"
            </div>
            <p class="mt-1 text-[11px] text-muted-foreground">
                "Gaps and paths come from the skill graph. No API key needed."
            </p>
        }
        .into_any()
    };
    view! {
        <div class="px-3">
            <ActionForm action=actions.select attr:class="space-y-2 rounded-md border bg-background p-2 shadow-sm">
                <input type="hidden" name="next" value=next/>
                <div class="flex items-center gap-2">
                    <span
                        class="flex size-7 shrink-0 items-center justify-center rounded-full bg-muted text-xs font-semibold text-foreground"
                        aria-hidden="true"
                    >
                        {data.initial}
                    </span>
                    <span class="min-w-0 flex-1">
                        <span class="block truncate text-sm font-medium leading-tight text-foreground">
                            {data.name}
                        </span>
                        <span class="block truncate text-[11px] text-muted-foreground">
                            {format!("Goal: {}", data.goal)}
                        </span>
                    </span>
                </div>
                <label class="block">
                    <span class="sr-only">"Switch profile"</span>
                    <select
                        name="profile"
                        class="flex h-8 max-lg:h-11 w-full rounded-md border border-input bg-background px-2 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    >
                        {options}
                    </select>
                </label>
                <div class="flex items-center gap-2">
                    <Button variant=ButtonVariant::Outline size=ButtonSize::Xs>"Switch"</Button>
                    <a
                        href="/profile/new"
                        class="ml-auto inline-flex max-lg:min-h-11 items-center gap-1 rounded-sm text-xs text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    >
                        <Icon name="plus" class="size-3.5"/>
                        "New profile"
                    </a>
                </div>
            </ActionForm>
        </div>
        <nav class="mt-4 px-3" aria-label="Main">
            <p class="px-2 pb-1 text-[11px] font-medium text-muted-foreground">"Learn"</p>
            <ul class="space-y-0.5">
                <li>
                    <a href="/" class=link(nav == Nav::Home) aria-current=aria(nav == Nav::Home)>
                        <Icon name="home"/>
                        "Next step"
                    </a>
                </li>
                <li>
                    <a href="/path" class=link(nav == Nav::Path) aria-current=aria(nav == Nav::Path)>
                        <Icon name="map"/>
                        "Path"
                    </a>
                </li>
                <li>
                    <a
                        href="/path/versions"
                        class=link(nav == Nav::Versions)
                        aria-current=aria(nav == Nav::Versions)
                    >
                        <Icon name="versions"/>
                        "Versions"
                    </a>
                </li>
                <li>
                    <a href="/profile" class=link(nav == Nav::Profile) aria-current=aria(nav == Nav::Profile)>
                        <Icon name="user"/>
                        "Profile"
                    </a>
                </li>
                <li>
                    <a href="/gaps" class=link(nav == Nav::Gaps) aria-current=aria(nav == Nav::Gaps)>
                        <Icon name="list"/>
                        "Gaps"
                        <span class="ml-auto font-mono text-[11px] text-muted-foreground">
                            {data.gap_count}
                        </span>
                    </a>
                </li>
            </ul>
        </nav>
        <div class="mx-3 mt-5 rounded-lg border bg-background p-3">
            <div class="flex items-baseline justify-between text-xs">
                <span class="font-medium text-foreground">{format!("Path v{}", data.version)}</span>
                <span class="text-muted-foreground tabular-nums">
                    {format!("{} gaps", data.gap_count)}
                </span>
            </div>
            <p class="mt-1 text-[11px] text-muted-foreground">
                "Gap edits and goal changes add a version."
            </p>
        </div>
        <div class="mt-5 p-3 lg:mt-auto">
            <div class="rounded-lg border bg-background p-3 text-xs">{mode}</div>
        </div>
    }
}
