//! Vim-like keyboard input. Keystrokes are intercepted before GPUI's own key
//! bindings, parsed against the keymap (counts, sequences, operators) and
//! turned into actions built by name, so this module knows no feature actions.

mod keymap;
mod parser;

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::rc::Rc;
use gpui::{App, AppContext, Entity, Global, KeyContext, Keystroke, OperatingSystem, Window};
use serde_json::json;
use crate::assets::Assets;
use crate::features::toasts::ToastExtension;
use crate::structs::Toast;
use keymap::{GLOBAL_CONTEXT, Keymap};
use parser::Feed;

pub use keymap::{KeymapError, Operator};
pub use parser::InputState;

/// Declares, in the action namespace `$namespace`, actions taking a `count`:
/// the number typed before their keys, 1 when omitted.
macro_rules! counted_actions {
    ($namespace:ident; $($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, PartialEq, serde::Deserialize, schemars::JsonSchema, gpui::Action)]
        #[action(namespace = $namespace)]
        pub struct $name {
            #[serde(default = "crate::input::default_count")]
            pub count: usize,
        }
    )*};
}

pub(crate) use counted_actions;

pub fn default_count() -> usize {
    1
}

/// Key context of text fields: inside it keystrokes reach the field, not the
/// keymap. The keys the field doesn't use are left to its owner (`KeyNotUsed`).
pub const TEXT_INPUT_CONTEXT: &str = "TextInput";
/// Key context around every modal.
pub const MODAL_CONTEXT: &str = "Modal";
/// Marks a key context as a boundary: the keymap looks for bindings from the
/// focused element outwards and stops there, `Global` included, so that keys
/// pressed inside run no action of the app around it. Every modal is one.
pub const BOUNDARY_CONTEXT: &str = "Boundary";

const DEFAULT_KEYMAP_PATH: &str = "keymaps/default.json";
const USER_KEYMAP_FILE: &str = "keymap.json";

/// Keys sent when a modifier is pressed and released alone.
const STANDALONE_MODIFIERS: &[&str] = &["shift", "control", "alt", "platform", "function"];

struct GlobalInputState(Entity<InputState>);

impl Global for GlobalInputState {}

struct GlobalKeymap(Rc<Keymap>);

impl Global for GlobalKeymap {}

/// Observable state of the command being typed. Requires `init`.
pub fn input_state(cx: &App) -> Entity<InputState> {
    cx.global::<GlobalInputState>().0.clone()
}

/// Loads the keymap and starts handling keystrokes.
pub fn init(cx: &mut App) {
    let keymap = Rc::new(load_keymap(cx));
    cx.set_global(GlobalKeymap(keymap));
    let state = cx.new(|_| InputState::default());
    cx.set_global(GlobalInputState(state.clone()));

    cx.intercept_keystrokes(move |event, window, cx| {
        let key = key_name(&event.keystroke, cx.platform_info().os);
        if STANDALONE_MODIFIERS.contains(&key.as_str()) {
            return;
        }
        if event.context_stack.iter().any(|context| context.contains(TEXT_INPUT_CONTEXT)) {
            return;
        }
        // Taken at each keystroke, since `reload_keymap` replaces it
        let keymap = cx.global::<GlobalKeymap>().0.clone();
        let contexts = active_contexts(&keymap, &event.context_stack);
        let bindings = keymap.bindings_for(&contexts);

        let feed = state.update(cx, |state, cx| {
            let feed = state.feed(&key, &bindings);
            cx.notify();
            feed
        });

        match feed {
            Feed::Unhandled => return,
            Feed::Pending | Feed::Cancelled => {}
            Feed::Action { name, args, count } => {
                dispatch(name, action_params(args, count), window, cx);
            }
            Feed::Operator { operator, argument, count: _ } => {
                dispatch(operator.action_name(), Some(json!({ "letter": argument })), window, cx);
            }
        }
        cx.stop_propagation();
    }).detach();
}

/// Reads the keymap files again and uses them from the next keystroke; the
/// keys typed so far are dropped, since they belonged to the old keymap.
/// An invalid user keymap is reported and the default one is used.
pub fn reload_keymap(cx: &mut App) {
    let keymap = Rc::new(load_keymap(cx));
    cx.set_global(GlobalKeymap(keymap));
    input_state(cx).update(cx, |state, cx| {
        state.reset();
        cx.notify();
    });
}

/// Sets up a keymap without any key.
#[cfg(test)]
pub fn init_without_keys(cx: &mut App) {
    cx.set_global(GlobalKeymap(Rc::default()));
}

/// The keys that run the action `name` from the focused element, like "g t". Requires `init`.
pub fn keys_for_action(name: &str, window: &Window, cx: &App) -> Option<String> {
    let keymap = &cx.global::<GlobalKeymap>().0;
    let context_stack = window.context_stack();
    let contexts = active_contexts(keymap, &context_stack);
    keymap.keys_for(name, &contexts).map(|keys| keys.join(" "))
}

/// Runs the action bound to `keystroke` alone, without sequences or counts, in
/// the contexts of the focused element. For the owners of a text field, which
/// the keymap leaves alone: they look up here the keys the field doesn't use.
/// Returns whether an action was found. Requires `init`.
pub fn dispatch_key(keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
    let keymap = cx.global::<GlobalKeymap>().0.clone();
    let key = key_name(keystroke, cx.platform_info().os);
    let context_stack = window.context_stack();
    let contexts = active_contexts(&keymap, &context_stack);
    let Some((name, args)) = keymap.action_for_key(&key, &contexts) else {
        return false;
    };
    dispatch(name, args.cloned(), window, cx);
    true
}

/// The binding's arguments, with "count" replaced by the typed one.
fn action_params(args: Option<&serde_json::Value>, count: Option<usize>) -> Option<serde_json::Value> {
    let mut params = args.cloned();
    if let Some(count) = count {
        match params.as_mut().and_then(|p| p.as_object_mut()) {
            Some(object) => { object.insert("count".into(), json!(count)); }
            None => params = Some(json!({ "count": count })),
        }
    }
    params
}

fn dispatch(name: &str, params: Option<serde_json::Value>, window: &mut Window, cx: &mut App) {
    match cx.build_action(name, params) {
        Ok(action) => window.dispatch_action(action, cx),
        Err(e) => {
            log::warn!("Could not build action {name}: {e}");
            cx.toast(Toast::warning(format!("The keymap binds an invalid action: {name}")).details(e.to_string()));
        }
    }
}

/// Writes a keystroke the way the keymap does: the typed character when there
/// is one ("T", "'"), otherwise the key with its modifiers ("ctrl-o", "escape").
fn key_name(keystroke: &Keystroke, os: OperatingSystem) -> String {
    let modifiers = &keystroke.modifiers;
    let has_command_modifier = modifiers.control || modifiers.alt || modifiers.platform || modifiers.function;
    match &keystroke.key_char {
        Some(c) if !has_command_modifier && !c.trim().is_empty() => c.clone(),
        _ => keystroke.unparse(os),
    }
}

/// Keymap contexts matching the focused element, innermost first, then the
/// global one; inside a boundary, only those up to the boundary.
fn active_contexts<'a>(keymap: &'a Keymap, stack: &[KeyContext]) -> Vec<&'a str> {
    let mut contexts = Vec::new();
    for key_context in stack.iter().rev() {
        for name in keymap.context_names() {
            if name != GLOBAL_CONTEXT && key_context.contains(name) && !contexts.contains(&name) {
                contexts.push(name);
            }
        }
        if key_context.contains(BOUNDARY_CONTEXT) {
            return contexts;
        }
    }
    contexts.push(GLOBAL_CONTEXT);
    contexts
}

/// The default keymap's JSON, comments included, as embedded in the app.
pub fn default_keymap_json() -> String {
    let file = Assets::get(DEFAULT_KEYMAP_PATH).expect("the default keymap is embedded");
    String::from_utf8_lossy(&file.data).into_owned()
}

/// The default keymap, extended by the user's one when present.
/// An invalid user keymap is reported and ignored.
fn load_keymap(cx: &mut App) -> Keymap {
    // Copied, so that the toasts below can borrow the app
    let action_names = cx.all_action_names().to_vec();
    let is_action = |name: &str| action_names.contains(&name);
    let default = default_keymap_json();
    let default = default.as_str();

    if let Some(path) = user_keymap_path() {
        match fs::read_to_string(&path) {
            Ok(user) => match Keymap::parse(&[default, &user], is_action) {
                Ok(keymap) => return keymap,
                Err(e) => {
                    log::warn!("Ignoring keymap {}: {e}", path.display());
                    cx.toast(Toast::warning("The keymap has problems: using the default one").details(e.to_string()).persistent());
                }
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                log::warn!("Could not read keymap {}: {e}", path.display());
                cx.toast(Toast::warning("Could not read the keymap: using the default one").details(e.to_string()).persistent());
            }
        }
    }
    Keymap::parse(&[default], is_action).expect("the default keymap is valid")
}

pub fn user_keymap_path() -> Option<PathBuf> {
    quickfiles_core::paths::config_dir().map(|dir| dir.join(USER_KEYMAP_FILE))
}
