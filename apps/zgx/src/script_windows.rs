//! The interface's own windows (`ui.window`), Settings say: each open while its state is, in Zeron's
//! chrome (the inset title bar and glass the main window has), and brought to the front by
//! `app.raise_window`.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use zgx_desktop::{Tabbing, WindowContext, WindowHandle, WindowOptions};
use zgx_script::{ScriptHost, Value};

pub fn follow(cx: &mut WindowContext, host: &ScriptHost, inspect: bool) {
    let open: Rc<RefCell<HashMap<String, WindowHandle>>> = Rc::default();
    let raised = open.clone();
    host.action("app.raise_window", move |id| {
        let Value::Str(id) = id else { return };
        if let Some(handle) = raised.borrow().get(id.as_ref()).filter(|h| !h.is_closed()) {
            handle.request_focus();
        }
    });
    let (factory, runtime, list, host) = (
        cx.windows.clone(),
        cx.ui.runtime.clone(),
        host.windows(),
        host.clone(),
    );
    let shown = open.clone();
    let keep = cx.ui.runtime.effect(move || {
        let windows = list.get();
        let gone: Vec<String> = shown
            .borrow()
            .keys()
            .filter(|id| !windows.iter().any(|w| &w.id == *id))
            .cloned()
            .collect();
        for id in gone {
            if let Some(handle) = shown.borrow_mut().remove(&id) {
                runtime.untracked(|| handle.close());
            }
        }
        for window in windows {
            let wanted = window.open.get().truthy();
            let showing = shown
                .borrow()
                .get(&window.id)
                .is_some_and(|h| !h.is_closed());
            if wanted && !showing {
                let (min_size, max_size) = host.window_size_limits(&window.id);
                let options = WindowOptions {
                    title: window.title.clone(),
                    min_size,
                    max_size,
                    frame_autosave: window.frame_autosave.clone(),
                    tabbing: match window.tabbing.as_deref() {
                        Some("preferred") => Tabbing::Preferred,
                        Some("disallowed") => Tabbing::Disallowed,
                        _ => Tabbing::Automatic,
                    },
                    ..crate::zeron_window(window.width, window.height)
                };
                let (content, state, id, title) = (
                    host.clone(),
                    window.open.clone(),
                    window.id.clone(),
                    window.title.clone(),
                );
                let own = host.window_extras(&window.id).state;
                let handle = factory.open(options, move |wcx| {
                    if let Some(own) = own {
                        let (active, shown, viewport) = (
                            wcx.ui.observe_window_active(),
                            wcx.ui.observe_shown(),
                            wcx.viewport.clone(),
                        );
                        let keep = wcx.ui.runtime.effect(move || {
                            for (state, now) in [
                                (&own.active, Value::Bool(active.get())),
                                (&own.shown, Value::Bool(shown.get())),
                            ] {
                                if state.with_untracked(|was| *was != now) {
                                    state.set(now);
                                }
                            }
                            let (width, height) = viewport.get();
                            let now = zgx_script::window_size_value(width, height);
                            if own.size.with_untracked(|was| *was != now) {
                                own.size.set(now);
                            }
                        });
                        wcx.on_closed(move || drop(keep));
                    }
                    let closing = id.clone();
                    wcx.on_closed(move || {
                        if state.with_untracked(Value::truthy) {
                            state.set(Value::Bool(false));
                        }
                        if inspect {
                            zgx_script::inspect::forget_window(&closing);
                        }
                    });
                    let view = wcx.render(content.window_view(&id));
                    if inspect {
                        let session = zgx_script::inspect::Session::new(
                            &wcx.ui,
                            view,
                            &content,
                            Some(wcx.inspector.clone()),
                        );
                        zgx_script::inspect::register_window(&id, &title, session);
                    }
                });
                shown.borrow_mut().insert(window.id.clone(), handle);
            } else if !wanted
                && showing
                && let Some(handle) = shown.borrow_mut().remove(&window.id)
            {
                runtime.untracked(|| handle.close());
            }
        }
    });
    cx.on_closed(move || {
        drop(keep);
        for (_, handle) in open.borrow_mut().drain() {
            handle.close();
        }
    });
}
