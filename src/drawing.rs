use crate::{
    brands::{self, Brand},
    config::{BarMetric, Config},
    model::*,
    ui::State,
};
use objc2::AnyThread;
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_app_kit::*;
use objc2_foundation::*;

pub const WIDTH: f64 = 540.;
const INSET: f64 = 20.;
const CONTENT: f64 = WIDTH - 2. * INSET;
const HISTORY_HEIGHT: f64 = 53.;
pub fn height(c: &Config) -> f64 {
    608. + if c.graph { HISTORY_HEIGHT } else { 0. }
}
pub const FOOTER_HEIGHT: f64 = 50.;
pub const FOOTER_BUTTON_HEIGHT: f64 = 30.;
pub fn footer_button_y(height: f64) -> f64 {
    height - FOOTER_HEIGHT + 10.
}
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
pub fn color(hex: &str, alpha: f64) -> Retained<NSColor> {
    let n = u32::from_str_radix(&hex[1..], 16).unwrap_or(0);
    NSColor::colorWithSRGBRed_green_blue_alpha(
        ((n >> 16) & 255) as f64 / 255.,
        ((n >> 8) & 255) as f64 / 255.,
        (n & 255) as f64 / 255.,
        alpha,
    )
}
pub fn fill(r: NSRect, c: &NSColor, radius: f64) {
    c.setFill();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius).fill();
}
pub fn outline(r: NSRect, c: &NSColor, radius: f64) {
    c.setStroke();
    let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius);
    p.setLineWidth(1.);
    p.stroke();
}
pub fn text(s: &str, r: NSRect, size: f64, c: &NSColor) {
    aligned(s, r, size, c, NSTextAlignment::Left);
}
fn aligned(s: &str, r: NSRect, size: f64, c: &NSColor, align: NSTextAlignment) {
    // AppKit drawing is confined to the main thread; the attribute values match their keys.
    unsafe {
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(
            size,
            if size >= 13. {
                NSFontWeightMedium
            } else {
                NSFontWeightRegular
            },
        );
        let paragraph = NSMutableParagraphStyle::new();
        paragraph.setAlignment(align);
        paragraph.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let attrs = NSDictionary::from_slices(
            &[
                NSFontAttributeName,
                NSForegroundColorAttributeName,
                NSParagraphStyleAttributeName,
            ],
            &[
                &*font as &AnyObject,
                c as &AnyObject,
                &*paragraph as &AnyObject,
            ],
        );
        NSString::from_str(s).drawInRect_withAttributes(r, Some(&attrs));
    }
}
struct PanelInk {
    background: Retained<NSColor>,
    surface: Retained<NSColor>,
    mint: Retained<NSColor>,
    primary: Retained<NSColor>,
    muted: Retained<NSColor>,
    rule: Retained<NSColor>,
    warning: Retained<NSColor>,
    critical: Retained<NSColor>,
}

impl PanelInk {
    fn new(c: &Config) -> Self {
        // Use the graphite palette for untouched X1 defaults without rewriting preferences.
        let themed = |value: &str, old: &str, new: &str| {
            color(
                if value.eq_ignore_ascii_case(old) {
                    new
                } else {
                    value
                },
                1.,
            )
        };
        Self {
            background: themed(&c.background, "#202229", "#23262D"),
            surface: color(&c.foreground, 0.047),
            mint: themed(&c.green, "#33FF52", "#9AC6B8"),
            primary: themed(&c.foreground, "#F2F3F7", "#D8DAE1"),
            muted: themed(&c.muted, "#8B909B", "#A5ABB7"),
            rule: color(&c.foreground, 0.085),
            warning: themed(&c.yellow, "#FFCE65", "#D8BD93"),
            critical: themed(&c.red, "#FF8D87", "#DBA4A4"),
        }
    }

    fn value(&self, level: AlertLevel) -> &NSColor {
        match level {
            AlertLevel::Normal => &self.primary,
            AlertLevel::Warning => &self.warning,
            AlertLevel::Critical => &self.critical,
        }
    }

    fn label(&self, title: &str, x: f64, y: f64, w: f64) {
        text(title, rect(x, y, w, 17.), 11., &self.muted);
    }

    fn divider(&self, y: f64) {
        fill(rect(INSET, y, CONTENT, 1.), &self.rule, 0.);
    }

    fn card(&self, x: f64, y: f64, w: f64, h: f64) {
        fill(rect(x, y, w, h), &self.surface, 14.);
    }
}

fn shown(value: &str) -> &str {
    if value == "--" { "—" } else { value }
}

fn right(s: &str, r: NSRect, size: f64, c: &NSColor) {
    aligned(s, r, size, c, NSTextAlignment::Right);
}
fn mark(brand: Brand, x: f64, y: f64, size: f64) {
    let image = brand.image();
    unsafe {
        image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            rect(x, y, size, size),
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            0.84,
            true,
            None,
        );
    }
}

fn header(state: &State, ink: &PanelInk, source: &str, fallback: &str, detail: &str) {
    let sample = state.sample.as_ref();
    mark(Brand::Kairos, INSET, 16., 34.);
    text(source, rect(64., 11., 310., 26.), 19., &ink.primary);
    ink.label(detail, 64., 36., 340.);
    let (status, dot) = if sample.is_some() {
        ("En vivo", &ink.mint)
    } else if state.history.is_empty() {
        ("Esperando", &ink.muted)
    } else {
        ("Sin conexión", &ink.critical)
    };
    let x = if sample.is_some() { 467. } else { 432. };
    fill(rect(x, 21., 6., 6.), dot, 3.);
    right(
        status,
        rect(x + 9., 16., WIDTH - INSET - x - 9., 18.),
        12.,
        dot,
    );
    right(
        if sample.is_some() {
            &state.updated
        } else {
            fallback
        },
        rect(413., 36., 107., 17.),
        11.,
        &ink.muted,
    );
}

pub fn panel(state: &State) {
    let c = &state.config;
    let ink = PanelInk::new(c);
    fill(rect(0., 0., WIDTH, height(c)), &ink.background, 0.);
    ink.divider(height(c) - FOOTER_HEIGHT);
    if state.kind == Some(ServerKind::OpenAI) {
        catalog_panel(state, &ink);
        return;
    }
    let sample = state.sample.as_ref();
    let detail = sample.map_or_else(
        || state.error.clone(),
        |s| {
            let mut line = s.s("/hostname");
            if s.n("/uptime") >= 0. {
                line.push_str(&format!("  ·  Activo {}", uptime(s.n("/uptime"))));
            }
            line.push_str(&format!("  ·  Cada {} s", c.open_interval));
            line
        },
    );
    header(state, &ink, "Kairos", "Monitor", &detail);
    profiles(sample, &ink);
    let extra = if c.graph { HISTORY_HEIGHT } else { 0. };
    inference(state, &ink, extra);
    resources(state, &ink, 224. + extra);
    creative(sample, &ink, 344. + extra);
    gpt_panel(state, &ink, 440. + extra);
}

fn profiles(sample: Option<&Sample>, ink: &PanelInk) {
    use crate::profile::Profile::*;
    let selected = sample.and_then(Sample::profile);
    let w = CONTENT / 4.;
    fill(rect(INSET, 63., CONTENT, 32.), &ink.surface, 12.);
    for (i, (profile, hex)) in [
        (Ultra, "#ABC4DA"),
        (Max, "#D4BB9F"),
        (Pro, "#A0C5B9"),
        (Creative, "#BFB4D8"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = INSET + i as f64 * w;
        let active = selected == Some(profile);
        let tint = color(hex, 1.);
        if active {
            fill(
                rect(x + 3., 66., w - 6., 26.),
                &tint.colorWithAlphaComponent(0.14),
                9.,
            );
        }
        aligned(
            profile.label(),
            rect(x, 72., w, 16.),
            11.,
            if active { &tint } else { &ink.muted },
            NSTextAlignment::Center,
        );
    }
}

fn alternatives(s: &Sample, ink: &PanelInk, extra: f64) -> bool {
    let observed = &s.data["trialTelemetry"]["observation"];
    let Some(candidates) = observed["candidates"]
        .as_array()
        .filter(|v| !v.is_empty() && observed["state"] == "ambiguous")
    else {
        return false;
    };
    text(
        "Perfil sin confirmar",
        rect(34., 116., 270., 21.),
        15.,
        &ink.primary,
    );
    right(
        &format!("{} motores detectados", candidates.len()),
        rect(300., 119., 206., 17.),
        11.,
        &ink.warning,
    );
    // Several processes in one container can report the same model.
    let first = &candidates[0];
    if candidates.len() > 1
        && first["model"].is_string()
        && candidates.iter().all(|v| {
            v["model"] == first["model"]
                && v["container"] == first["container"]
                && v["ready"] == first["ready"]
        })
    {
        let name = first["model"].as_str().unwrap();
        let x = if let Some(brand) = brands::for_model(name) {
            mark(brand, 34., 145., 26.);
            70.
        } else {
            34.
        };
        text(name, rect(x, 145., 506. - x, 20.), 13., &ink.primary);
        let info = [
            first["container"].as_str(),
            first["engine"].as_str(),
            first["config"]["quantization"].as_str(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ·  ");
        ink.label(&info, x, 166., 506. - x);
        if extra > 0. {
            let config = &first["config"];
            let capacity =
                if number(&config["maxNumSeqs"]) > 0. && number(&config["maxModelLen"]) > 0. {
                    format!(
                        "{} × {} tokens",
                        decimal(number(&config["maxNumSeqs"])),
                        compact(number(&config["maxModelLen"]))
                    )
                } else {
                    String::new()
                };
            right(&capacity, rect(320., 196., 186., 17.), 11., &ink.muted);
            ink.label(
                match first["ready"].as_bool() {
                    Some(false) => "Motores no disponibles",
                    Some(true) => "Motores listos",
                    None => "Disponibilidad sin confirmar",
                },
                34.,
                196.,
                280.,
            );
        }
    } else {
        for (i, candidate) in candidates.iter().take(2).enumerate() {
            let y = 145. + i as f64 * (27. + extra / 4.);
            let name = candidate["model"]
                .as_str()
                .unwrap_or("Modelo sin identificar");
            let x = if let Some(brand) = brands::for_model(name) {
                mark(brand, 34., y, 18.);
                60.
            } else {
                34.
            };
            text(name, rect(x, y + 1., 399. - x, 18.), 12., &ink.primary);
            let ready = match candidate["ready"].as_bool() {
                Some(true) => "Listo",
                Some(false) => "No disponible",
                None => "Sin datos",
            };
            right(ready, rect(400., y + 1., 106., 17.), 11., &ink.muted);
            if extra > 0. {
                ink.label(
                    candidate["container"]
                        .as_str()
                        .or_else(|| candidate["engine"].as_str())
                        .unwrap_or(""),
                    x,
                    y + 17.,
                    390.,
                );
            }
        }
    }
    if extra > 0. {
        ink.label(
            "Kairos no ha identificado el motor que atiende la ruta principal.",
            34.,
            236.,
            470.,
        );
    }
    true
}

fn media(s: &Sample, ink: &PanelInk, extra: f64) {
    let [_, comfy, voice] = s.tools(s.creative_mode());
    let av = &s.data["audiovisual"];
    let age = s.age_ms();
    let job = av["comfy"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| crate::creative::fresh(v, age) && v["phase"] == "working");
    let elapsed = job.filter(|v| number(&v["observedMs"]) >= 0.).map(|v| {
        format!(
            "En curso · {:.0} s",
            (number(&v["observedMs"]) + number(&v["ageMs"]) + age) / 1000.
        )
    });
    let engine = if crate::creative::fresh(&av["voice"], age) {
        match av["voice"]["engine"].as_str() {
            Some("qwen") => "Qwen3-TTS 1.7B",
            Some("vox") => "VoxCPM2",
            Some("chat") => "Chatterbox",
            Some(name) => name,
            None => "",
        }
    } else {
        ""
    };
    for (i, (brand, title, value, detail)) in [
        (
            Brand::Comfy,
            "ComfyUI",
            comfy,
            elapsed.as_deref().unwrap_or(""),
        ),
        (Brand::Voice, "Kairos Voz", voice, engine),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 34. + i as f64 * 248.;
        mark(brand, x, 118., 22.);
        text(title, rect(x + 29., 120., 192., 20.), 14., &ink.primary);
        text(
            &value,
            rect(x, 149. + extra / 3., 224., 26.),
            18.,
            &ink.primary,
        );
        ink.label(detail, x, 180. + extra / 2., 224.);
    }
    fill(rect(269., 120., 1., 76. + extra), &ink.rule, 0.);
    if extra > 0. {
        let note = if av["partial"] == true {
            "Lectura parcial de actividad"
        } else {
            "Actividad audiovisual"
        };
        ink.label(note, 34., 235., 300.);
        if s.n("/memory/available") >= 0. {
            right(
                &format!("{} disponibles", gib(s.n("/memory/available"))),
                rect(336., 235., 170., 17.),
                11.,
                &ink.muted,
            );
        }
    }
}

fn idle_models(models: &[Option<&str>; 6], ink: &PanelInk, extra: f64) {
    text(
        "Sin modelo activo",
        rect(34., 115., 244., 21.),
        15.,
        &ink.primary,
    );
    right(
        "Modelos configurados",
        rect(304., 118., 202., 17.),
        11.,
        &ink.muted,
    );
    for (i, (profile, pair)) in ["ULTRA", "MAX", "PRO"]
        .into_iter()
        .zip(models.as_chunks::<2>().0)
        .enumerate()
    {
        let y = 141. + i as f64 * (22. + extra / 3.);
        ink.label(profile, 34., y + 1., 76.);
        for (x, name) in [122., 320.].into_iter().zip(pair) {
            if let Some(name) = name {
                if let Some(brand) = brands::for_model(name) {
                    mark(brand, x, y, 17.);
                }
                text(name, rect(x + 24., y, 163., 18.), 12., &ink.primary);
            }
        }
    }
}

fn inference(state: &State, ink: &PanelInk, extra: f64) {
    let s = state.sample.as_ref();
    ink.card(INSET, 105., CONTENT, 109. + extra);
    if let Some(sample) = s {
        if sample.media_only() {
            return media(sample, ink, extra);
        }
        if sample.profile().is_none()
            && let Some(models) = &sample.family.idle_models
        {
            return idle_models(models, ink, extra);
        }
        if sample.profile().is_none()
            && sample.family.detail.is_none()
            && sample.throughput().is_none()
            && alternatives(sample, ink, extra)
        {
            return;
        }
    }
    let tp = s.and_then(Sample::throughput);
    let n = |key: &str| tp.map_or(-1., |v| number(&v[key]));
    let name = s
        .and_then(|s| {
            if s.profile() == Some(crate::profile::Profile::Creative) {
                return s.current_model().or(Some("Creativo · Imagen, vídeo y voz"));
            }
            s.family.detail.as_deref().or_else(|| s.current_model())
        })
        .unwrap_or(if s.is_some() {
            "Perfil sin confirmar"
        } else {
            "Inferencia"
        });

    let x = if let Some(brand) = brands::for_model(name) {
        mark(brand, 34., 116., 20.);
        62.
    } else {
        34.
    };
    text(name, rect(x, 116., 348. - x, 22.), 15., &ink.primary);
    let context = s
        .filter(|s| s.current_model().is_some())
        .map_or(-1., |s| number(&s.active_service()["maxModelLen"]));
    let ttft = tp
        .map(|t| &t["recentTtft"])
        .filter(|v| v["available"] == true)
        .map_or(-1., |v| number(&v["seconds"]));
    let mut meta = Vec::new();
    if context > 0. {
        meta.push(format!("Ctx {}", compact(context)));
    }
    if ttft >= 0. {
        meta.push(format!("TTFT {ttft:.2} s"));
    }
    right(
        &meta.join(" · "),
        rect(349., 119., 157., 17.),
        11.,
        &ink.muted,
    );
    let kind = tp.and_then(|v| v["prefillTpsKind"].as_str());
    let prefill = match kind {
        Some("input") => "Entrada reciente",
        Some("completed") => "Último prefill",
        _ => "Prefill",
    };
    for (i, (title, value, accent)) in [
        ("Generación", s.map_or(-1., |s| s.tps), color("#A3BFD7", 1.)),
        (prefill, s.map_or(-1., Sample::prefill), ink.mint.clone()),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 34. + i as f64 * 248.;
        text(title, rect(x, 151., 106., 20.), 12., &accent);
        let value = if value >= 0. {
            format!("{} t/s", compact(value))
        } else {
            "—".into()
        };
        right(&value, rect(x + 106., 143., 118., 30.), 21., &ink.primary);
        if state.config.graph {
            history_panel(state, ink, x, i == 1, &accent);
        }
    }
    fill(rect(269., 146., 1., 25. + extra), &ink.rule, 0.);
    let caption = if n("running") >= 0. && n("waiting") >= 0. {
        format!(
            "{} en curso  ·  {} en cola",
            decimal(n("running")),
            decimal(n("waiting"))
        )
    } else if s.is_some_and(|s| s.data["trialTelemetry"]["state"] == "ambiguous") {
        "Varios motores detectados".into()
    } else {
        "Sin señal de inferencia".into()
    };
    ink.label(&caption, 34., 186. + extra, 222.);
    let consumers = if tp.is_some() {
        s.map(Sample::consumers).unwrap_or_default()
    } else {
        String::new()
    };
    right(
        &consumers,
        rect(260., 186. + extra, 246., 18.),
        11.,
        &ink.muted,
    );
}

fn history_panel(state: &State, ink: &PanelInk, x: f64, prefill: bool, accent: &NSColor) {
    let readings = state
        .history
        .iter()
        .map(|v| if prefill { v.2 } else { v.1 });
    let peak = readings.clone().fold(-1., f64::max);
    if peak < 0. {
        ink.label("Sin muestras", x, 188., 224.);
        return;
    }
    let count = state.history.len();
    if count == 1 {
        ink.label("Esperando más muestras", x, 188., 224.);
        return;
    }
    let path = NSBezierPath::bezierPath();
    let mut gap = true;
    for (i, v) in readings.enumerate() {
        if v < 0. {
            gap = true;
            continue;
        }
        let p = NSPoint::new(
            x + 224. * i as f64 / (count - 1).max(1) as f64,
            204. - 24. * v / peak.max(1.),
        );
        if gap {
            path.moveToPoint(p);
            path.lineToPoint(NSPoint::new(p.x + 0.5, p.y));
        } else {
            path.lineToPoint(p);
        }
        gap = false;
    }
    accent.setStroke();
    path.setLineWidth(1.35);
    path.stroke();
    let seconds = state
        .history
        .back()
        .unwrap()
        .0
        .duration_since(state.history.front().unwrap().0)
        .as_secs();
    let caption = format!("{seconds} s  ·  Máx. {} t/s", compact(peak));
    ink.label(&caption, x, 211., 224.);
}

fn resources(state: &State, ink: &PanelInk, y: f64) {
    let s = state.sample.as_ref();
    let n = |path: &str| s.map_or(-1., |s| s.n(path));
    let level = s.map_or([AlertLevel::Normal; 3], |s| s.bar_alerts(&state.config));
    let gpu = n("/gpu/0/utilization");
    let mem = n("/memory/percent");
    let cpu = n("/cpu/percent");
    let disk = s
        .and_then(|s| s.data["disk"].as_array())
        .and_then(|a| a.iter().find(|v| v["mount"] == "/"))
        .unwrap_or(&serde_json::Value::Null);
    let used = number(&disk["percent"]);
    let mut gpu_detail = Vec::new();
    if n("/gpu/0/temperature") >= 0. {
        gpu_detail.push(format!("{} °C", decimal(n("/gpu/0/temperature"))));
    }
    if n("/gpu/0/powerDraw") >= 0. {
        gpu_detail.push(format!("{} W", decimal(n("/gpu/0/powerDraw"))));
    }
    let mut cpu_detail = Vec::new();
    if n("/cpu/count") > 0. {
        cpu_detail.push(format!("{} núcl.", decimal(n("/cpu/count"))));
    }
    if n("/cpu/load/0") >= 0. {
        cpu_detail.push(format!("{:.2}", n("/cpu/load/0")));
    }
    let disk_detail = if number(&disk["used"]) >= 0. && number(&disk["total"]) > 0. {
        let scale = if number(&disk["total"]) >= 1099511627776. {
            1024.
        } else {
            1.
        };
        format!(
            "{:.1} / {:.1} {}",
            number(&disk["used"]) / 1073741824. / scale,
            number(&disk["total"]) / 1073741824. / scale,
            if scale > 1. { "TiB" } else { "GiB" }
        )
    } else {
        String::new()
    };
    let mem_detail = if n("/memory/available") >= 0. {
        format!("{} libres", gib(n("/memory/available")))
    } else {
        String::new()
    };
    ink.card(INSET, y, CONTENT, 88.);
    for (i, (title, value, pct, detail, accent)) in [
        (
            "GPU",
            percent(gpu),
            gpu,
            gpu_detail.join(" · "),
            ink.mint.clone(),
        ),
        (
            "Memoria",
            gib(n("/memory/used")),
            mem,
            mem_detail,
            color("#9FBFCE", 1.),
        ),
        (
            "CPU",
            percent(cpu),
            cpu,
            cpu_detail.join(" · "),
            color("#A9B5D2", 1.),
        ),
        (
            "Disco",
            percent(used),
            used,
            disk_detail,
            color("#CBB796", 1.),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = INSET + 125. * i as f64 + 3.;
        if i > 0 {
            fill(rect(x - 3., y + 14., 1., 60.), &ink.rule, 0.);
        }
        ink.label(title, x + 11., y + 10., 68.);
        let center = NSPoint::new(x + 96., y + 20.);
        outline(
            rect(center.x - 11., center.y - 11., 22., 22.),
            &ink.rule,
            12.,
        );
        if pct > 0. {
            let path = NSBezierPath::bezierPath();
            path.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle(
                center,
                11.,
                -90.,
                -90. + 3.6 * pct.min(100.),
            );
            path.setLineWidth(2.);
            accent.setStroke();
            path.stroke();
        }
        text(
            shown(&value),
            rect(x + 10., y + 32., 102., 30.),
            21.,
            ink.value(level.get(i).copied().unwrap_or(AlertLevel::Normal)),
        );
        ink.label(&detail, x + 11., y + 62., 102.);
    }
    let gpu_name = s
        .and_then(|s| s.data["gpu"][0]["name"].as_str())
        .unwrap_or("—");
    let x = if gpu_name.starts_with("NVIDIA") {
        mark(Brand::Nvidia, INSET, y + 94., 18.);
        44.
    } else {
        INSET
    };
    ink.label(gpu_name, x, y + 96., 183. - x);
    let swap = n("/memory/swapPercent");
    if swap >= 0. {
        ink.label(&format!("Swap {}", percent(swap)), 189., y + 96., 90.);
    }
    let rx = rate(n("/network/rxPerSec"));
    let tx = rate(n("/network/txPerSec"));
    right(
        &format!("Red   ↓ {}   ↑ {}  B/s", shown(&rx), shown(&tx)),
        rect(287., y + 96., 233., 18.),
        11.,
        &ink.muted,
    );
}

fn creative(sample: Option<&Sample>, ink: &PanelInk, y: f64) {
    use crate::creative::Mode;
    let mode = sample.map_or(Mode::Unknown, Sample::creative_mode);
    let accent = color("#BFB4D8", 1.);
    ink.card(INSET, y, CONTENT, 86.);
    text(
        "Creativo",
        rect(34., y + 10., 200., 21.),
        14.,
        if mode.active() { &accent } else { &ink.primary },
    );
    let label = if mode.active() && sample.is_some_and(|s| s.data["creative"]["armed"] == true) {
        "Activo · Gestión automática"
    } else {
        mode.label()
    };
    right(
        label,
        rect(242., y + 12., 264., 17.),
        12.,
        match mode {
            Mode::Active | Mode::Manual => &accent,
            Mode::Lost | Mode::Protected => &ink.warning,
            _ => &ink.muted,
        },
    );
    let mut tools = sample
        .map(|s| s.tools(mode))
        .unwrap_or_else(|| std::array::from_fn(|_| "—".into()));
    if let Some(s) = sample.filter(|s| s.media_only()) {
        for (detail, key) in tools[1..].iter_mut().zip(["comfy", "voice"]) {
            *detail = match s.data["creative"]["requested"][key].as_bool() {
                Some(true) => "Solicitado",
                Some(false) => "Sin solicitar",
                None => "Sin datos",
            }
            .into();
        }
    }
    for (i, (brand, title)) in [
        (Brand::Meta, "Glimmer"),
        (Brand::Comfy, "ComfyUI"),
        (Brand::Voice, "Kairos Voz"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 34. + i as f64 * 161.;
        mark(brand, x, y + 45., 20.);
        text(title, rect(x + 27., y + 39., 120., 18.), 13., &ink.primary);
        ink.label(&tools[i], x + 27., y + 58., 129.);
    }
}

fn gpt_panel(state: &State, ink: &PanelInk, y: f64) {
    use crate::usage;
    let data = state
        .sample
        .as_ref()
        .map(Sample::usage)
        .unwrap_or(&serde_json::Value::Null);
    let used = usage::used(data);
    mark(Brand::OpenAI, INSET, y + 10., 18.);
    text(
        "GPT / Codex · Uso semanal",
        rect(46., y + 10., 360., 20.),
        14.,
        &ink.primary,
    );
    let Some(weekly) = usage::weekly(data).filter(|_| used >= 0.) else {
        ink.label(usage::reason(data), INSET, y + 39., CONTENT);
        ink.label("Consulta Uso en Kairos Dash.", INSET, y + 58., CONTENT);
        return;
    };
    let real = if used < 70. {
        &*ink.mint
    } else {
        ink.value(AlertLevel::for_value(used, 70., 90.))
    };
    right(
        &usage::percentage(used),
        rect(439., y + 8., 81., 30.),
        20.,
        real,
    );
    let now = usage::now();
    let reset = usage::epoch(&data["weeklyPace"]["resetIso"])
        .or_else(|| usage::epoch(&weekly["resetsAtIso"]))
        .or_else(|| weekly["resetsAt"].as_f64());
    let remaining = percent((100. - used).max(0.));
    let reset_text = reset.map_or_else(
        || format!("{remaining} disponible · sin fecha de reinicio"),
        |epoch| {
            let formatter = NSDateFormatter::new();
            formatter.setDateFormat(Some(ns_string!("dd/MM HH:mm")));
            let date = NSDate::dateWithTimeIntervalSince1970(epoch);
            let hours = ((epoch - now) / 3600.).max(0.) as u64;
            format!(
                "{remaining} disponible · Reinicio {} · {} d {} h",
                formatter.stringFromDate(&date),
                hours / 24,
                hours % 24,
            )
        },
    );
    ink.label(&reset_text, INSET, y + 35., CONTENT);
    let rail_y = y + 60.;
    let pace = usage::pace(data, now);
    let actual = pace.as_ref().map_or(used.clamp(0., 100.), |p| p.real);
    fill(rect(INSET, rail_y, CONTENT, 7.), &ink.rule, 3.5);
    if actual > 0. {
        fill(
            rect(INSET, rail_y, CONTENT * actual / 100., 7.),
            &real.colorWithAlphaComponent(0.55),
            3.5,
        );
    }
    let Some(pace) = pace else {
        ink.label("Sin ritmo proporcional disponible", INSET, y + 83., CONTENT);
        return;
    };
    let delta = pace.real - pace.limit;
    let accent = color("#CFB697", 1.);
    if delta != 0. {
        let band = if delta > 0. {
            ink.critical.colorWithAlphaComponent(0.24)
        } else {
            accent.colorWithAlphaComponent(0.16)
        };
        fill(
            rect(
                INSET + CONTENT * pace.real.min(pace.limit) / 100.,
                rail_y,
                CONTENT * delta.abs() / 100.,
                7.,
            ),
            &band,
            0.,
        );
    }
    let mut begin = 0.;
    for (i, day) in pace.days.iter().take(8).enumerate() {
        let end = number(&day["expectedPercent"]).clamp(0., 100.);
        if end > 0. && end < 100. && i + 1 < pace.days.len() {
            fill(
                rect(INSET + CONTENT * end / 100., rail_y, 1., 7.),
                &ink.muted,
                0.,
            );
        }
        let start = INSET + CONTENT * begin / 100.;
        let span = CONTENT * (end - begin) / 100.;
        if span >= 20. {
            text(
                day["weekday"].as_str().unwrap_or(""),
                rect(start + 3., y + 73., span - 6., 15.),
                10.,
                if day["isToday"] == true {
                    &ink.primary
                } else {
                    &ink.muted
                },
            );
        }
        begin = end;
    }
    for (value, mark) in [(pace.real, real), (pace.limit, &*accent)] {
        fill(
            rect(INSET + (CONTENT - 2.) * value / 100., rail_y - 3., 2., 13.),
            mark,
            1.,
        );
    }
    text(
        &format!("Límite proporcional {}", usage::percentage(pace.limit)),
        rect(INSET, y + 94., 295., 17.),
        11.,
        &accent,
    );
    let verdict = if delta > 0. { "Exceso" } else { "Margen" };
    right(
        &format!("{verdict} · {:.1} puntos", delta.abs()).replace('.', ","),
        rect(323., y + 94., 197., 17.),
        11.,
        &ink.muted,
    );
}

fn catalog_panel(state: &State, ink: &PanelInk) {
    let detail = if state.sample.is_some() {
        "Esta API publica modelos, no métricas de hardware."
    } else {
        &state.error
    };
    header(
        state,
        ink,
        &state
            .sample
            .as_ref()
            .map(|s| s.s("/hostname"))
            .unwrap_or("Servidor de modelos".into()),
        "OpenAI",
        detail,
    );
    let models = state
        .sample
        .as_ref()
        .map_or(&[][..], |s| s.models.as_slice());
    let heading = if state.sample.is_some() {
        format!("Modelos disponibles · {}", models.len())
    } else {
        "Modelos disponibles".into()
    };
    text(&heading, rect(INSET, 102., CONTENT, 23.), 14., &ink.primary);
    if models.is_empty() {
        ink.label(
            if state.sample.is_some() {
                "El servidor no anuncia modelos activos."
            } else {
                "Pulsa Refrescar o revisa la URL en Ajustes."
            },
            INSET,
            138.,
            CONTENT,
        );
        return;
    }
    let capacity = ((height(&state.config) - FOOTER_HEIGHT - 164.) / 28.) as usize;
    for (i, model) in models.iter().take(capacity).enumerate() {
        let y = 134. + i as f64 * 28.;
        let x = if let Some(brand) = brands::for_model(model) {
            mark(brand, INSET, y, 16.);
            44.
        } else {
            INSET
        };
        text(model, rect(x, y, WIDTH - INSET - x, 20.), 13., &ink.primary);
        ink.divider(y + 22.);
    }
    if models.len() > capacity {
        ink.label(
            &format!(
                "{} más · Lista completa en Ajustes",
                models.len() - capacity
            ),
            INSET,
            142. + capacity as f64 * 28.,
            CONTENT,
        );
    }
}
/// Transparent template: AppKit owns the selected state and light/dark text tint.
/// The optional static background belongs to the native button backing layer.
pub const BAR_PADDING: f64 = 4.;
pub struct AlertValue {
    pub value: String,
    pub frame: NSRect,
    pub level: AlertLevel,
}
pub struct BarArtwork {
    pub image: Retained<NSImage>,
    pub alerts: Vec<AlertValue>,
}
pub fn soft_alert_color(level: AlertLevel, dark: bool) -> Retained<NSColor> {
    color(
        match (level, dark) {
            (AlertLevel::Warning, false) => "#936B37",
            (AlertLevel::Warning, true) => "#D1AE78",
            (AlertLevel::Critical, false) => "#A45256",
            (AlertLevel::Critical, true) => "#D39396",
            (AlertLevel::Normal, _) => unreachable!("only affected values use custom color"),
        },
        1.,
    )
}
pub fn alert_values(values: &[AlertValue], dark: bool, offset: NSPoint) {
    for value in values {
        let mut frame = value.frame;
        frame.origin.x += offset.x;
        frame.origin.y += offset.y;
        text(
            &value.value,
            frame,
            10.,
            &soft_alert_color(value.level, dark),
        );
    }
}
pub fn bar(state: &State) -> BarArtwork {
    let c = &state.config;
    let catalog = state.kind == Some(ServerKind::OpenAI);
    let values = if catalog {
        [
            state
                .sample
                .as_ref()
                .map(|s| format!("{} modelos", compact(s.models.len() as f64)))
                .unwrap_or_else(|| "— modelos".into()),
            String::new(),
            String::new(),
            String::new(),
        ]
    } else {
        let b =
            state
                .sample
                .as_ref()
                .map(Sample::bar)
                .unwrap_or(["—".into(), "—".into(), "—".into()]);
        [
            b[0].clone(),
            b[1].clone(),
            b[2].clone(),
            state
                .sample
                .as_ref()
                .map(|s| percent(crate::usage::used(s.usage())))
                .unwrap_or_else(|| "—".into()),
        ]
    };
    let base_levels = state
        .sample
        .as_ref()
        .map(|s| s.bar_alerts(c))
        .unwrap_or([AlertLevel::Normal; 3]);
    let gpt_level = state
        .sample
        .as_ref()
        .map(|s| AlertLevel::for_value(crate::usage::used(s.usage()), 70., 90.))
        .unwrap_or(AlertLevel::Normal);
    let levels = [base_levels[0], base_levels[1], base_levels[2], gpt_level];
    let enabled = if catalog {
        [true, false, false, false]
    } else {
        [c.show_gpu, c.show_memory, c.show_tps, c.show_gpt]
    };
    bar_image(
        c.bar_order,
        enabled,
        values,
        levels,
        catalog,
        state.sample.is_some(),
        state
            .sample
            .as_ref()
            .is_some_and(|s| s.creative_mode().active()),
    )
}

pub fn preview(order: [BarMetric; 4], enabled: [bool; 4], dark: bool) -> Retained<NSImage> {
    let image = bar_image(
        order,
        enabled,
        ["42%", "24G", "128", "38%"].map(String::from),
        [AlertLevel::Normal; 4],
        false,
        true,
        false,
    )
    .image;
    image.setTemplate(false);
    if dark {
        #[allow(deprecated)]
        image.lockFocusFlipped(true);
        NSColor::whiteColor().setFill();
        NSRectFillUsingOperation(
            rect(0., 0., image.size().width, 18.),
            NSCompositingOperation::SourceIn,
        );
        #[allow(deprecated)]
        image.unlockFocus();
    }
    image
}
fn bar_image(
    order: [BarMetric; 4],
    enabled: [bool; 4],
    values: [String; 4],
    levels: [AlertLevel; 4],
    catalog: bool,
    online: bool,
    creative: bool,
) -> BarArtwork {
    let names = if catalog {
        ["cube", "", "", ""]
    } else {
        [
            "cpu",
            "memorychip",
            if creative {
                "wand.and.stars"
            } else {
                "bolt.fill"
            },
            "",
        ]
    };
    let capacities = if catalog {
        ["9999 modelos", "", "", ""]
    } else {
        ["100%", "999G", "999M", "100%"]
    };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(10., unsafe { NSFontWeightRegular });
    let attrs =
        NSDictionary::from_slices(&[unsafe { NSFontAttributeName }], &[&*font as &AnyObject]);
    // Fixed, bounded numeric columns. Right alignment keeps both outside margins at 4 pt.
    // Changes in digits, alert severity or connectivity never resize the menu-bar item.
    let mut items = Vec::new();
    for metric in order {
        let i = metric.index();
        if !enabled[i] {
            continue;
        }
        let symbol = if i == 3 {
            Some(Brand::OpenAI.image())
        } else {
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(names[i]),
                None,
            )
        };
        let (w, h) = symbol
            .as_ref()
            .map(|symbol| {
                let size = symbol.size();
                let scale = (if i == 2 { 7. } else { 9. } / size.width).min(9. / size.height);
                ((size.width * scale).ceil(), (size.height * scale).ceil())
            })
            .unwrap_or((0., 0.));
        // The font attribute contains a retained NSFont of the required type.
        let text_width =
            unsafe { NSString::from_str(capacities[i]).sizeWithAttributes(Some(&attrs)) }
                .width
                .ceil();
        let actual_width =
            unsafe { NSString::from_str(&values[i]).sizeWithAttributes(Some(&attrs)) }
                .width
                .ceil()
                + 1.;
        let gap = if symbol.is_some() || i == 2 { 1. } else { 0. };
        items.push((
            symbol,
            if i == 2 { 7. } else { w },
            h,
            &values[i],
            text_width,
            actual_width,
            gap,
            levels[i],
        ));
    }
    const ITEM_GAP: f64 = 2.;
    let width = items
        .iter()
        .map(|(_, w, _, _, tw, _, gap, _)| w + gap + tw)
        .sum::<f64>()
        + ITEM_GAP * items.len().saturating_sub(1) as f64;
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(width.max(1.), 18.));
    #[allow(deprecated)]
    image.lockFocusFlipped(true);
    let alpha = if online { 1. } else { 0.4 };
    let ink = NSColor::blackColor().colorWithAlphaComponent(alpha);
    let mut alerts = Vec::new();
    let mut x = 0.;
    for (index, (symbol, w, h, value, tw, actual_width, gap, level)) in items.iter().enumerate() {
        if index > 0 {
            x += ITEM_GAP;
        }
        if let Some(symbol) = symbol {
            let sw = w.min(h * symbol.size().width / symbol.size().height);
            unsafe {
                symbol.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    rect(x + (*w - sw) / 2., (18. - h) / 2., sw, *h),
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    alpha,
                    true,
                    None,
                );
            }
        }
        // Center the visible capitals/digits, rather than the font's line box.
        let text_y = 9. - font.ascender() + font.capHeight() / 2.;
        let frame = rect(x + w + gap + tw - actual_width, text_y, *actual_width, 16.);
        if *level == AlertLevel::Normal {
            text(value, frame, 10., &ink);
        } else {
            alerts.push(AlertValue {
                value: (*value).clone(),
                frame,
                level: *level,
            });
        }
        x += w + gap + tw;
    }
    // A single black alpha mask also supports the non-template light preview.
    NSColor::blackColor().setFill();
    NSRectFillUsingOperation(rect(0., 0., width, 18.), NSCompositingOperation::SourceIn);
    #[allow(deprecated)]
    image.unlockFocus();
    image.setTemplate(true);
    BarArtwork { image, alerts }
}
