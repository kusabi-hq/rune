//! A `Menu` opened at a point (`Menu::at`) is the in-window pop-up menu where no native one
//! exists: it opens where the app says, with or without a trigger, and is used from the keyboard.

use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el, text};
use rune_kit::{Kit, Menu, MenuItem, root};

#[derive(Default)]
struct State {
    at: Option<(f32, f32)>,
    picked: Vec<&'static str>,
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let k = Kit::neutral(true);
    let button = el()
        .key("open")
        .size(120.0, 32.0)
        .focusable(true)
        .on_key(|s: &mut State, ev, _| {
            let enter = matches!(ev.key, Key::Enter);
            if enter {
                s.at = Some((40.0, 100.0));
            }
            enter
        })
        .child(text("Einfügen"));
    let pick = |name: &'static str| move |s: &mut State| { s.picked.push(name); s.at = None; };
    let mut layer = Vec::new();
    let menu = Menu::new("pop")
        .trigger(button)
        .item(MenuItem::new("Zeilen oberhalb").on_select(pick("above")))
        .item(MenuItem::new("Zeilen unterhalb").disabled(true).on_select(pick("below")))
        .separator()
        .item(MenuItem::new("Spalten links").on_select(pick("left")))
        .open(s.at.is_some())
        .on_close(|s: &mut State| s.at = None);
    let menu = match s.at {
        Some((x, y)) => menu.at(x, y),
        None => menu,
    };
    let body = menu.build(&k, &mut layer);
    root(col().padding(20.0).child(body).child(el().key("other").size(120.0, 32.0).focusable(true)), layer)
}

fn settle(rt: &mut Runtime<State>) {
    rt.frame(0.0);
    for _ in 0..60 { rt.frame(1.0 / 60.0); }
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    settle(rt);
}

fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
}

fn rect_of(rt: &Runtime<State>, key: &str) -> Option<[f32; 4]> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
}

fn opened() -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (400.0, 300.0), Env::new(true, 1.0));
    settle(&mut rt);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt).as_deref(), Some("open"));
    press(&mut rt, Key::Enter);
    assert!(rt.state.at.is_some());
    rt
}

#[test]
fn opens_at_the_point_and_keys_skip_a_disabled_item_to_pick_one() {
    let mut rt = opened();
    let menu = rect_of(&rt, "pop-menu").expect("the menu is open");
    assert!((menu[0] - 40.0).abs() < 1.0 && (menu[1] - 100.0).abs() < 1.0, "its corner is at the point: {menu:?}");
    assert_eq!(focused(&rt).as_deref(), Some("pop-item0"), "the first item has focus as it opens");
    press(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("pop-item3"), "the disabled item and the separator are skipped");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.picked, ["left"]);
    assert!(rect_of(&rt, "pop-menu").is_none(), "picking closes it");
    assert_eq!(focused(&rt).as_deref(), Some("open"), "focus returns to where it was");
}

#[test]
fn escape_closes_it_and_picks_nothing() {
    let mut rt = opened();
    assert_eq!(focused(&rt).as_deref(), Some("pop-item0"));
    press(&mut rt, Key::Escape);
    assert!(rt.state.at.is_none() && rect_of(&rt, "pop-menu").is_none());
    assert!(rt.state.picked.is_empty());
    assert_eq!(focused(&rt).as_deref(), Some("open"));
}

#[test]
fn a_point_at_the_window_edge_keeps_the_menu_inside_it() {
    let mut rt = opened();
    rt.update(|s, _| s.at = Some((395.0, 295.0)));
    settle(&mut rt);
    let menu = rect_of(&rt, "pop-menu").expect("open");
    assert!(menu[0] >= 0.0 && menu[1] >= 0.0 && menu[0] + menu[2] <= 400.01 && menu[1] + menu[3] <= 300.01, "{menu:?}");
}
