//! Hand-ported shadcn/ui components: Button, Badge, Card, Field, Alert, Sheet, CodeBlock and
//! the icons they use. Class strings follow DESIGN.md Components; Tailwind scans this file.

use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    #[default]
    Default,
    Sm,
    Xs,
    Icon,
}

/// The shadcn Button classes for a variant and size.
pub fn button_classes(variant: ButtonVariant, size: ButtonSize) -> String {
    let base = "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-md text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50";
    let variant = match variant {
        ButtonVariant::Default => "bg-primary text-primary-foreground shadow hover:bg-primary/90",
        ButtonVariant::Secondary => {
            "bg-secondary text-secondary-foreground shadow-sm hover:bg-secondary/80"
        }
        ButtonVariant::Outline => {
            "border border-input bg-background shadow-sm hover:bg-accent hover:text-accent-foreground"
        }
        ButtonVariant::Ghost => "hover:bg-accent hover:text-accent-foreground",
        ButtonVariant::Destructive => {
            "bg-destructive text-destructive-foreground shadow-sm hover:bg-destructive/90"
        }
        ButtonVariant::Link => "text-primary underline-offset-4 hover:underline",
    };
    let size = match size {
        ButtonSize::Default => "h-9 max-lg:h-11 px-4 py-2",
        ButtonSize::Sm => "h-8 max-lg:h-11 px-3 text-xs",
        ButtonSize::Xs => "h-7 px-2 text-xs max-lg:h-11",
        ButtonSize::Icon => "size-9 max-lg:size-11",
    };
    format!("{base} {variant} {size}")
}

/// A submit button.
#[component]
pub fn Button(
    #[prop(optional)] variant: ButtonVariant,
    #[prop(optional)] size: ButtonSize,
    #[prop(optional)] aria_label: Option<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <button type="submit" class=button_classes(variant, size) aria-label=aria_label>
            {children()}
        </button>
    }
}

/// A link styled as a button.
#[component]
pub fn LinkButton(
    href: &'static str,
    #[prop(optional)] variant: ButtonVariant,
    #[prop(optional)] size: ButtonSize,
    children: Children,
) -> impl IntoView {
    view! {
        <a href=href class=button_classes(variant, size)>
            {children()}
        </a>
    }
}

/// A shadcn Badge. Variants: outline, primary, success, warning, info, destructive.
/// Kind badges are `full` (pill shaped). A `wrap` badge breaks long text onto more lines
/// instead of widening the page on a phone.
#[component]
pub fn Badge(
    #[prop(default = "outline")] variant: &'static str,
    #[prop(optional)] full: bool,
    #[prop(optional)] wrap: bool,
    children: Children,
) -> impl IntoView {
    let shape = if full { "rounded-full" } else { "rounded-md" };
    let space = if wrap {
        "max-w-full whitespace-normal"
    } else {
        "whitespace-nowrap"
    };
    let colors = match variant {
        "primary" => "border-primary/30 bg-primary/10 text-primary",
        "success" => "border-transparent bg-success-muted text-success",
        "warning" => "border-transparent bg-warning-muted text-warning",
        "info" => "border-transparent bg-info-muted text-info",
        "destructive" => "border-transparent bg-destructive text-destructive-foreground",
        _ => "text-foreground",
    };
    let class = format!(
        "inline-flex items-center gap-1 border px-2 py-0.5 text-xs font-semibold {space} {shape} {colors}"
    );
    view! { <span class=class>{children()}</span> }
}

/// Source badge: every generated block says where it came from.
#[component]
pub fn SourceBadge(name: &'static str) -> impl IntoView {
    view! {
        <span class="inline-flex items-center gap-1 rounded-sm border px-1.5 font-mono text-[11px] font-semibold leading-[18px] text-muted-foreground">
            <span class="font-normal">"source:"</span>
            {name}
        </span>
    }
}

/// Node chip: a dashed mono chip naming a graph node or concept.
#[component]
pub fn NodeChip(text: String) -> impl IntoView {
    view! {
        <span class="inline-flex items-center gap-1 whitespace-nowrap rounded-sm border border-dashed px-1.5 font-mono text-[11px] leading-[18px] text-muted-foreground">
            {text}
        </span>
    }
}

/// A code snippet with a small language label. Scrolls sideways inside its own box, so a
/// long line never widens the page; put it in a `min-w-0` container.
#[component]
pub fn CodeBlock(label: String, code: String) -> impl IntoView {
    view! {
        <div class="min-w-0">
            <p class="mb-1 font-mono text-[10px] text-muted-foreground">{label}</p>
            <pre class="overflow-x-auto rounded-md border bg-code px-3 py-2.5 font-mono text-xs leading-relaxed"><code>{code}</code></pre>
        </div>
    }
}

/// Text with `backtick` spans rendered as inline code, as the transfer table writes them.
pub fn inline_code(text: String) -> impl IntoView {
    text.split('`')
        .enumerate()
        .map(|(i, part)| {
            let part = part.to_string();
            if i % 2 == 1 {
                view! { <code class="rounded-sm bg-muted px-1 font-mono text-[0.86em]">{part}</code> }
                    .into_any()
            } else {
                part.into_any()
            }
        })
        .collect_view()
}

/// A shadcn Card.
#[component]
pub fn Card(children: Children) -> impl IntoView {
    view! {
        <section class="rounded-xl border bg-card text-card-foreground shadow-sm">{children()}</section>
    }
}

/// A card title with an optional description.
#[component]
pub fn CardHeader(
    title: &'static str,
    #[prop(optional)] description: Option<&'static str>,
) -> impl IntoView {
    view! {
        <div>
            <h2 class="text-base font-semibold">{title}</h2>
            {description.map(|d| view! { <p class="text-sm text-muted-foreground">{d}</p> })}
        </div>
    }
}

/// The shadcn Input classes; an invalid field gets the destructive border and ring.
pub fn input_classes(invalid: bool) -> &'static str {
    if invalid {
        "flex h-9 max-lg:h-11 w-full rounded-md border bg-transparent px-3 py-1 text-sm shadow-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 border-destructive focus-visible:ring-destructive"
    } else {
        "flex h-9 max-lg:h-11 w-full rounded-md border bg-transparent px-3 py-1 text-sm shadow-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 border-input focus-visible:ring-ring"
    }
}

/// The shadcn Select classes.
pub fn select_classes(invalid: bool) -> &'static str {
    if invalid {
        "flex h-9 max-lg:h-11 w-full items-center rounded-md border bg-background px-3 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-2 border-destructive focus-visible:ring-destructive"
    } else {
        "flex h-9 max-lg:h-11 w-full items-center rounded-md border bg-background px-3 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-2 border-input focus-visible:ring-ring"
    }
}

/// A text input posted as `form[id]`. An error sets `aria-invalid` and shows the message
/// under the field; the entered value is kept. Pass `label` only when no visible
/// `<label for=id>` names the input: it becomes the `aria-label`.
#[component]
pub fn Field(
    id: String,
    value: String,
    #[prop(optional_no_strip)] label: Option<String>,
    #[prop(optional_no_strip)] error: Option<&'static str>,
    #[prop(optional)] placeholder: Option<&'static str>,
    #[prop(default = "text")] inputmode: &'static str,
) -> impl IntoView {
    let name = format!("form[{id}]");
    let describedby = error.map(|_| format!("{id}-error"));
    view! {
        <input
            id=id.clone()
            name=name
            value=value
            aria-label=label
            inputmode=inputmode
            class=input_classes(error.is_some())
            placeholder=placeholder
            aria-invalid=error.map(|_| "true")
            aria-describedby=describedby
        />
        <FieldMessage id=id error=error/>
    }
}

/// The error message under a field, if any.
#[component]
pub fn FieldMessage(
    id: String,
    #[prop(optional_no_strip)] error: Option<&'static str>,
) -> impl IntoView {
    error.map(|message| {
        view! {
            <p id=format!("{id}-error") class="mt-1 text-xs text-destructive">
                {message}
            </p>
        }
    })
}

/// A shadcn Alert with `role="status"`. Variants: success, warning, info, destructive.
#[component]
pub fn Alert(variant: &'static str, children: Children) -> impl IntoView {
    let colors = match variant {
        "success" => "border-success/30 bg-success-muted text-success",
        "warning" => "border-warning/30 bg-warning-muted text-warning",
        "info" => "border-info/30 bg-info-muted text-info",
        _ => "border-destructive/50 text-destructive",
    };
    view! {
        <div role="status" class=format!("rounded-lg border px-4 py-3 text-sm {colors}")>
            {children()}
        </div>
    }
}

/// Which side a [`Sheet`] opens from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetSide {
    /// The menu: from the left, hidden from `lg` up, where the sidebar is always shown.
    #[default]
    Left,
    /// The Tutor: from the right, hidden from `xl` up, where the Tutor column is shown. Its
    /// toggle is fixed in the top bar's right corner; leave room for it there.
    Right,
}

/// A side sheet for small screens: a `<details>` disclosure, so it opens without JavaScript.
/// `open` renders it open (an entry link brought the learner here).
#[component]
pub fn Sheet(
    label: &'static str,
    #[prop(optional)] side: SheetSide,
    #[prop(optional)] open: bool,
    children: Children,
) -> impl IntoView {
    let (details, slot, icon, panel) = match side {
        SheetSide::Left => (
            "group lg:hidden",
            "menu-sheet",
            "menu",
            "absolute left-0 top-14 z-20 flex max-h-[calc(100vh-3.5rem)] w-72 max-w-[85vw] flex-col overflow-y-auto border-b border-r bg-sidebar pb-2 pt-3 text-sidebar-foreground shadow-lg",
        ),
        SheetSide::Right => (
            "group fixed right-4 top-2.5 z-30 max-lg:top-1.5 lg:right-6 xl:hidden",
            "tutor-sheet",
            "chat",
            "fixed bottom-0 right-0 top-14 z-20 flex w-[min(100vw,420px)] flex-col border-l bg-background shadow-lg",
        ),
    };
    view! {
        <details class=details open=open data-slot=slot>
            <summary
                class="inline-flex size-9 max-lg:size-11 cursor-pointer list-none items-center justify-center rounded-md hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                aria-label=label
            >
                <Icon name=icon/>
                <span class="sr-only">{label}</span>
            </summary>
            <div class=panel>{children()}</div>
        </details>
    }
}

/// Inline lucide-style icons: 2px stroke on a 24 grid.
#[component]
pub fn Icon(name: &'static str, #[prop(default = "size-4")] class: &'static str) -> impl IntoView {
    let path = match name {
        "user" => view! {
            <circle cx="12" cy="8" r="4"></circle>
            <path d="M6 21v-2a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v2"></path>
        }
        .into_any(),
        "list" => {
            view! { <path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"></path> }.into_any()
        }
        "plus" => view! { <path d="M5 12h14M12 5v14"></path> }.into_any(),
        "menu" => view! { <path d="M4 6h16M4 12h16M4 18h16"></path> }.into_any(),
        "search" => view! {
            <circle cx="11" cy="11" r="7"></circle>
            <path d="m20 20-3.5-3.5"></path>
        }
        .into_any(),
        "chat" => view! { <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"></path> }.into_any(),
        "home" => view! { <path d="M3 10.5 12 3l9 7.5V21h-6v-6H9v6H3z"></path> }.into_any(),
        "map" => view! {
            <path d="M9 4 3 6v14l6-2 6 2 6-2V4l-6 2-6-2z"></path>
            <path d="M9 4v14M15 6v14"></path>
        }
        .into_any(),
        "versions" => view! {
            <circle cx="6" cy="6" r="3"></circle>
            <circle cx="18" cy="18" r="3"></circle>
            <path d="M13 6h3a2 2 0 0 1 2 2v7M11 18H8a2 2 0 0 1-2-2V9"></path>
        }
        .into_any(),
        _ => view! { <path d="M20 6 9 17l-5-5"></path> }.into_any(),
    };
    view! {
        <svg
            class=format!("{class} shrink-0")
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
        >
            {path}
        </svg>
    }
}
