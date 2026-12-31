use crate::{
    PARTS, Setup, dew,
    scene::{Camera, Face, Renderer, fail, flat, pick},
};
use std::{cell::RefCell, fmt::Write, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
use web_sys::{
    Document, Element, Event, HtmlAnchorElement, HtmlCanvasElement, HtmlInputElement,
    HtmlSelectElement, PointerEvent, WheelEvent, Window,
};

type Shared = Rc<RefCell<App>>;
struct App {
    win: Window,
    doc: Document,
    canvas: HtmlCanvasElement,
    render: Option<Renderer>,
    camera: Camera,
    now: Setup,
    a: Option<Setup>,
    faces: Vec<Face>,
    drag: Option<(i32, f32, f32)>,
    hit: Option<usize>,
}
fn el(doc: &Document, id: &str) -> Result<Element, JsValue> {
    doc.get_element_by_id(id).ok_or_else(|| fail(id))
}
fn value(v: Option<f64>) -> String {
    v.map_or_else(|| "—".to_owned(), |n| format!("{n:.1}"))
}
fn bind<T: JsCast + 'static>(
    target: &web_sys::EventTarget,
    name: &str,
    f: impl FnMut(T) + 'static,
) -> Result<(), JsValue> {
    let mut f = f;
    let callback = Closure::<dyn FnMut(Event)>::new(move |ev: Event| {
        if let Ok(ev) = ev.dyn_into::<T>() {
            f(ev);
        }
    });
    target.add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())?;
    callback.forget();
    Ok(())
}
impl App {
    fn el(&self, id: &str) -> Element {
        el(&self.doc, id).expect("static page element")
    }
    fn input(&self, id: &str) -> HtmlInputElement {
        self.el(id).unchecked_into()
    }
    fn select(&self, id: &str) -> HtmlSelectElement {
        self.el(id).unchecked_into()
    }
    fn text(&self, id: &str, s: &str) {
        self.el(id).set_text_content(Some(s));
    }
    fn visible(&self, id: &str, on: bool) {
        let e = self.el(id);
        if on {
            let _ = e.remove_attribute("hidden");
        } else {
            let _ = e.set_attribute("hidden", "");
        }
    }
    fn hash(&self) -> Option<Setup> {
        Setup::decode(self.win.location().hash().ok()?.strip_prefix('#')?)
    }
    fn set_controls(&self) {
        let s = self.now;
        for (id, v) in [("inside", s.inside), ("rh", s.rh), ("outside", s.outside)] {
            self.input(id).set_value_as_number(v);
        }
        for (id, v) in [("glass", s.glass), ("frame", s.frame), ("wall", s.wall)] {
            self.select(id).set_selected_index(v as i32);
        }
        self.input("corner").set_checked(s.corner);
        self.select("preset").set_value(match s.outside {
            -1.9 => "-1.9",
            -12. => "-12",
            _ => "custom",
        });
    }
    fn read(&mut self) {
        let n = |id, prev| {
            let x = self.input(id).value_as_number();
            if x.is_finite() { x } else { prev }
        };
        self.now = Setup {
            inside: n("inside", self.now.inside),
            rh: n("rh", self.now.rh),
            outside: n("outside", self.now.outside),
            glass: self.select("glass").selected_index() as usize,
            frame: self.select("frame").selected_index() as usize,
            wall: self.select("wall").selected_index() as usize,
            corner: self.input("corner").checked(),
        }
        .clean();
        self.text("share", "링크 공유");
        self.update();
    }
    fn draw(&mut self) {
        let stage = self.el("stage").get_bounding_client_rect();
        let w = stage.width().max(1.);
        let h = stage.height().max(1.);
        let dpr = self.win.device_pixel_ratio().clamp(1., 2.);
        let (bw, bh) = ((w * dpr).round() as u32, (h * dpr).round() as u32);
        let three = self.render.as_ref().filter(|r| !r.lost());
        self.visible("room", three.is_some());
        self.visible("flat", three.is_none());
        self.text(
            "mode",
            match (three.is_some(), self.a.is_some()) {
                (true, false) => "3D · 드래그 / 휠",
                (true, true) => "3D · A 윤곽",
                (false, false) => "2D 단면",
                (false, true) => "2D · A 점선",
            },
        );
        for i in 0..5 {
            if let Ok(Some(b)) = self.doc.query_selector(&format!("[data-view='{i}']")) {
                if three.is_some() {
                    let _ = b.remove_attribute("disabled");
                } else {
                    let _ = b.set_attribute("disabled", "");
                }
            }
        }
        let a = self.a.map(Setup::readings);
        let now = self.now.readings();
        if let Some(r) = three {
            if self.canvas.width() != bw {
                self.canvas.set_width(bw);
            }
            if self.canvas.height() != bh {
                self.canvas.set_height(bh);
            }
            self.faces = self.camera.faces((w / h) as f32);
            r.draw(bw as i32, bh as i32, &self.faces, now, a, self.now.outside);
        } else {
            self.el("flat").set_inner_html(&flat(now, a));
        }
    }
    fn hover(&mut self, hit: Option<usize>) {
        if let Some(i) = self.hit
            && let Some(row) = self.doc.get_element_by_id(&format!("part-{i}"))
        {
            let _ = row.remove_attribute("data-hit");
        }
        self.hit = hit;
        self.visible("tip", hit.is_some());
        if let Some(i) = hit {
            let t = self.now.readings()[i].temp;
            let d = value(dew(self.now.inside, self.now.rh));
            self.text("tip", &format!("{} {t:.1}°C · 이슬점 {d}°C", PARTS[i]));
            if let Some(row) = self.doc.get_element_by_id(&format!("part-{i}")) {
                let _ = row.set_attribute("data-hit", "true");
            }
        }
    }
    fn update(&mut self) {
        let s = self.now;
        let r = s.readings();
        let i = s.coldest();
        let c = r[i];
        let dp = dew(s.inside, s.rh);
        let (level, title, reason) = if c.wet {
            (
                "wet",
                "결로 생겨요 (곰팡이 위험)",
                format!("{} {:.1}°C ≤ 이슬점 {}°C", PARTS[i], c.temp, value(dp)),
            )
        } else if c.mold {
            (
                "near",
                "아슬아슬 · 곰팡이 위험",
                format!("{} 표면 RH {:.0}% ≥ 80%", PARTS[i], c.rh),
            )
        } else if c.margin.is_some_and(|m| m < 2.) || c.rh >= 75. {
            (
                "near",
                "아슬아슬",
                format!("{} 표면 RH {:.0}% · 80%에 가까워요", PARTS[i], c.rh),
            )
        } else {
            (
                "ok",
                "괜찮아요",
                format!("{}도 표면 RH {:.0}%로 80% 미만이에요", PARTS[i], c.rh),
            )
        };
        let mold = s.limit(0.8);
        let wet = s.limit(1.);
        let fix = if level == "ok" {
            "지금 실내 습도를 유지해 보세요.".into()
        } else {
            format!(
                "습도를 {:.0}% 이하로 낮춰 보세요.",
                (mold - 0.01).floor().max(0.)
            )
        };
        let _ = self.el("status").set_attribute("data-level", level);
        self.text("verdict", title);
        self.text("reason", &reason);
        self.text("fix", &fix);
        self.text(
            "limits",
            &format!("허용 실내 RH 경계 · 결로 {wet:.1}% / 곰팡이 {mold:.1}%"),
        );
        self.visible("a-head", self.a.is_some());
        let _ = self.el("pin").set_attribute(
            "aria-pressed",
            if self.a.is_some() { "true" } else { "false" },
        );
        self.text(
            "pin",
            if self.a.is_some() {
                "A 해제"
            } else {
                "A 고정"
            },
        );
        let a = self.a.map(Setup::readings);
        let mut rows = String::new();
        for (i, r) in r.iter().enumerate() {
            let risk = if r.wet {
                "wet"
            } else if r.mold {
                "mold"
            } else {
                "ok"
            };
            let _ = write!(
                rows,
                "<tr id='part-{i}' data-risk='{risk}'><th scope='row'>{}</th><td>{:.1}</td><td>{:.0}%</td><td>{}</td>",
                PARTS[i],
                r.temp,
                r.rh,
                value(r.margin)
            );
            if let Some(a) = a {
                let _ = write!(
                    rows,
                    "<td title='A {:.1}°C → 현재 {1:.1}°C'>{0:.1} / {2:+.1}</td>",
                    a[i].temp,
                    r.temp,
                    r.temp - a[i].temp
                );
            }
            rows.push_str("</tr>");
        }
        self.el("rows").set_inner_html(&rows);
        self.el("graph").set_inner_html(&graph(s, self.a));
        self.text(
            "onset",
            &match s.onset() {
                Some(t) => format!("{t:.1}°C 이하부터 결로 · 실내 조건 고정"),
                None => "실내 RH 0% · 결로 임계 없음".into(),
            },
        );
        self.draw();
        self.hover(self.hit);
    }
    fn csv(&self) -> Result<(), JsValue> {
        let mut csv = String::from(
            "\u{feff}scenario,outside_c,part,surface_c,surface_rh_pct,margin_c,condensation,mold_indicator\r\n",
        );
        for (label, s) in [("now", Some(self.now)), ("A", self.a)] {
            if let Some(s) = s {
                for t in -20..=10 {
                    for (i, r) in (Setup {
                        outside: f64::from(t),
                        ..s
                    })
                    .readings()
                    .iter()
                    .enumerate()
                    {
                        let _ = write!(
                            csv,
                            "{label},{t},{},{:.3},{:.3},{},{},{}\r\n",
                            PARTS[i],
                            r.temp,
                            r.rh,
                            r.margin.map_or_else(String::new, |x| format!("{x:.3}")),
                            r.wet,
                            r.mold
                        );
                    }
                }
            }
        }
        let parts = js_sys::Array::of1(&JsValue::from_str(&csv));
        let blob = web_sys::Blob::new_with_str_sequence(&parts)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)?;
        let a = self
            .doc
            .create_element("a")?
            .dyn_into::<HtmlAnchorElement>()?;
        a.set_href(&url);
        a.set_download("dew-fit-sweep.csv");
        a.click();
        let cleanup = Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        });
        self.win
            .set_timeout_with_callback_and_timeout_and_arguments_0(cleanup.unchecked_ref(), 1000)?;
        Ok(())
    }
}
fn graph(s: Setup, a: Option<Setup>) -> String {
    let at = |s: Setup, t: f64| {
        let s = Setup { outside: t, ..s };
        s.readings()[s.coldest()].temp
    };
    let dp = dew(s.inside, s.rh);
    let mut low = at(s, -20.);
    let mut high = at(s, 10.).max(low);
    for v in [
        at(s, 10.),
        dp.unwrap_or(low),
        a.map_or(low, |a| at(a, -20.)),
        a.map_or(low, |a| at(a, 10.)),
    ] {
        low = low.min(v);
        high = high.max(v);
    }
    let y = |t: f64| 76. - (t - low + 1.) / (high - low + 2.) * 66.;
    let x = |t: f64| 30. + (t + 20.) * 9.;
    let mut g = String::from(
        r##"<svg viewBox="0 0 320 98" role="img" aria-label="외기 대비 최저 표면온도 그래프"><path d="M30 10V76H300" fill="none" stroke="#7287a0"/>"##,
    );
    if let Some(t) = s.onset().filter(|&t| t >= -20.) {
        let _ = write!(
            g,
            r##"<rect x="30" y="10" width="{}" height="66" fill="#ff8866" opacity=".15"/>"##,
            x(t.min(10.)) - 30.
        );
    }
    if let Some(d) = dp {
        let py = y(d);
        let _ = write!(
            g,
            r##"<path d="M30 {py}H300" stroke="#ffad8d" stroke-dasharray="4 3"/><text x="298" y="{}" text-anchor="end" fill="#ffc7b3" font-size="10">이슬점</text>"##,
            py - 3.
        );
    }
    for (s, stroke, dash) in [(a, "#c9c4ff", "5 4"), (Some(s), "#73ecd4", "none")] {
        if let Some(s) = s {
            let mut points = String::new();
            for i in -20..=10 {
                let t = f64::from(i);
                let _ = write!(points, "{:.1},{:.1} ", x(t), y(at(s, t)));
            }
            let _ = write!(
                g,
                r#"<polyline points="{points}" fill="none" stroke="{stroke}" stroke-width="2" stroke-dasharray="{dash}"/>"#
            );
        }
    }
    for (xx, label) in [(30., "−20"), (120., "−10"), (210., "0"), (300., "10°C")] {
        let _ = write!(
            g,
            r##"<text x="{xx}" y="91" text-anchor="middle" fill="#abc0d4" font-size="11">{label}</text>"##
        );
    }
    let _ = write!(
        g,
        r##"<text x="27" y="17" text-anchor="end" fill="#abc0d4" font-size="9">{high:.0}°</text><text x="27" y="75" text-anchor="end" fill="#abc0d4" font-size="9">{low:.0}°</text></svg>"##
    );
    g
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let win = web_sys::window().ok_or_else(|| fail("window"))?;
    let doc = win.document().ok_or_else(|| fail("document"))?;
    let canvas = el(&doc, "room")?.dyn_into::<HtmlCanvasElement>()?;
    let render = Renderer::new(&canvas);
    let mut initial = App {
        win: win.clone(),
        doc: doc.clone(),
        canvas: canvas.clone(),
        render,
        camera: Camera::preset(0),
        now: Setup::default(),
        a: None,
        faces: vec![],
        drag: None,
        hit: None,
    };
    initial.now = initial.hash().unwrap_or_default();
    initial.set_controls();
    initial.update();
    let app: Shared = Rc::new(RefCell::new(initial));
    for id in [
        "inside", "rh", "outside", "glass", "frame", "wall", "corner", "preset",
    ] {
        let a = app.clone();
        let control = el(&doc, id)?;
        bind::<Event>(&control, "input", move |_| {
            let mut a = a.borrow_mut();
            if id == "preset" {
                let v = a.select("preset").value();
                if let Ok(t) = v.parse() {
                    a.input("outside").set_value_as_number(t);
                } else {
                    let _ = a.input("outside").focus();
                }
            }
            if id == "outside" {
                a.select("preset").set_value("custom");
            }
            a.read();
        })?;
        if ["inside", "rh", "outside"].contains(&id) {
            let a = app.clone();
            bind::<Event>(&control, "change", move |_| {
                let a = a.borrow();
                let n = match id {
                    "inside" => a.now.inside,
                    "rh" => a.now.rh,
                    _ => a.now.outside,
                };
                a.input(id).set_value_as_number(n);
            })?;
        }
    }
    let a = app.clone();
    bind::<Event>(&el(&doc, "pin")?.into(), "click", move |_| {
        let mut a = a.borrow_mut();
        a.a = if a.a.is_none() { Some(a.now) } else { None };
        a.update();
    })?;
    let a = app.clone();
    bind::<Event>(&el(&doc, "share")?.into(), "click", move |_| {
        let a = a.borrow();
        let hash = format!("#{}", a.now.encode());
        if a.win
            .history()
            .and_then(|h| h.replace_state_with_url(&JsValue::NULL, "", Some(&hash)))
            .is_ok()
            && let Ok(url) = a.win.location().href()
        {
            let _ = a.win.prompt_with_message_and_default(
                "링크를 복사해 공유하세요. 입력 조건이 포함됩니다.",
                &url,
            );
            a.text("share", "링크 준비됨");
        }
    })?;
    let a = app.clone();
    bind::<Event>(&el(&doc, "csv")?.into(), "click", move |_| {
        let a = a.borrow();
        if a.csv().is_err() {
            a.text("csv", "저장 실패");
        }
    })?;
    for i in 0..5 {
        let a = app.clone();
        if let Some(button) = doc.query_selector(&format!("[data-view='{i}']"))? {
            bind::<Event>(&button, "click", move |_| {
                let mut a = a.borrow_mut();
                if i < 3 {
                    a.camera = Camera::preset(i);
                    for j in 0..3 {
                        if let Ok(Some(b)) = a.doc.query_selector(&format!("[data-view='{j}']")) {
                            let _ = b.set_attribute(
                                "aria-pressed",
                                if i == j { "true" } else { "false" },
                            );
                        }
                    }
                } else {
                    a.camera.zoom =
                        (a.camera.zoom * if i == 3 { 0.88 } else { 1.14 }).clamp(0.65, 1.65);
                }
                a.draw();
                a.hover(None);
            })?;
        }
    }
    let a = app.clone();
    bind::<PointerEvent>(&canvas, "pointerdown", move |e| {
        let mut a = a.borrow_mut();
        let _ = a.canvas.set_pointer_capture(e.pointer_id());
        a.drag = Some((e.pointer_id(), e.client_x() as f32, e.client_y() as f32));
    })?;
    let a = app.clone();
    bind::<PointerEvent>(&canvas, "pointermove", move |e| {
        let mut a = a.borrow_mut();
        let (x, y) = (e.client_x() as f32, e.client_y() as f32);
        if let Some((p, px, py)) = a.drag.filter(|d| d.0 == e.pointer_id()) {
            a.camera.yaw = (a.camera.yaw + (x - px) * 0.008).clamp(-0.21, 1.12);
            a.camera.tilt = (a.camera.tilt + (y - py) * 0.008).clamp(-0.10, 0.65);
            a.drag = Some((p, x, y));
            a.draw();
        }
        let r = a.canvas.get_bounding_client_rect();
        let hit = pick(
            &a.faces,
            2. * (x - r.left() as f32) / r.width() as f32 - 1.,
            1. - 2. * (y - r.top() as f32) / r.height() as f32,
        );
        a.hover(hit);
    })?;
    for name in [
        "pointerup",
        "pointercancel",
        "lostpointercapture",
        "pointerleave",
    ] {
        let a = app.clone();
        bind::<PointerEvent>(&canvas, name, move |_| {
            let mut a = a.borrow_mut();
            a.drag = None;
            if name != "pointerup" {
                a.hover(None);
            }
        })?;
    }
    let a = app.clone();
    bind::<WheelEvent>(&canvas, "wheel", move |e| {
        e.prevent_default();
        let mut a = a.borrow_mut();
        a.camera.zoom = (a.camera.zoom * (-0.002 * e.delta_y() as f32).clamp(-0.2, 0.2).exp())
            .clamp(0.65, 1.65);
        a.draw();
        a.hover(None);
    })?;
    let a = app.clone();
    bind::<PointerEvent>(&el(&doc, "flat")?.into(), "pointermove", move |e| {
        let hit = e
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|el| el.get_attribute("data-part"))
            .and_then(|x| x.parse().ok());
        a.borrow_mut().hover(hit);
    })?;
    let a = app.clone();
    bind::<PointerEvent>(&el(&doc, "flat")?.into(), "pointerleave", move |_| {
        a.borrow_mut().hover(None)
    })?;
    let a = app.clone();
    bind::<Event>(&canvas, "webglcontextlost", move |e| {
        e.prevent_default();
        a.borrow_mut().draw();
    })?;
    let a = app.clone();
    bind::<Event>(&canvas, "webglcontextrestored", move |_| {
        let mut a = a.borrow_mut();
        a.render = Renderer::new(&a.canvas);
        a.draw();
    })?;
    let a = app.clone();
    bind::<Event>(&win, "resize", move |_| {
        let mut a = a.borrow_mut();
        a.draw();
        a.hover(None);
    })?;
    bind::<Event>(&win, "hashchange", move |_| {
        let mut a = app.borrow_mut();
        if let Some(s) = a.hash() {
            a.now = s;
            a.set_controls();
            a.update();
        }
    })?;
    Ok(())
}
