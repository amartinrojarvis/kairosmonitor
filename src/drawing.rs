use crate::{config::Config, model::*, ui::State};
use objc2::AnyThread;
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_app_kit::*;
use objc2_foundation::*;

pub const WIDTH: f64 = 540.;
const INSET: f64 = 20.;
const CONTENT: f64 = WIDTH - 2. * INSET;
const HISTORY_HEIGHT: f64 = 76.;
const CHARTS_Y: f64 = 346.;
pub fn height(c: &Config) -> f64 {
    550. + if c.graph { HISTORY_HEIGHT } else { 0. }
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
    // AppKit drawing is confined to the main thread; the attribute values match their keys.
    unsafe {
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(
            size,
            if size >= 17. {
                NSFontWeightMedium
            } else {
                NSFontWeightRegular
            },
        );
        let paragraph = NSMutableParagraphStyle::new();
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
    primary: Retained<NSColor>,
    muted: Retained<NSColor>,
    rule: Retained<NSColor>,
    warning: Retained<NSColor>,
    critical: Retained<NSColor>,
}

impl PanelInk {
    fn new(c: &Config) -> Self {
        Self {
            primary: color(&c.foreground, 1.),
            muted: color(&c.muted, 1.),
            rule: color(&c.foreground, 0.12),
            warning: color(&c.yellow, 1.),
            critical: color(&c.red, 1.),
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

    fn stat(&self, title: &str, value: &str, x: f64, y: f64, w: f64) {
        self.label(title, x, y, w);
        text(value, rect(x, y + 15., w, 18.), 12., &self.primary);
    }
}

fn shown(value: &str) -> &str {
    if value == "--" { "—" } else { value }
}

fn header(state: &State, ink: &PanelInk, source: &str, fallback: &str, detail: &str) {
    let c = &state.config;
    let sample = state.sample.as_ref();
    let host = sample.map(|s| s.s("/hostname"));
    let title = host
        .as_deref()
        .filter(|host| *host != "--")
        .unwrap_or(fallback);
    ink.label(source, INSET, 16., 366.);
    text(title, rect(INSET, 32., 366., 32.), 23., &ink.primary);
    ink.label(detail, INSET, 65., CONTENT);

    let (status, dot) = if sample.is_some() {
        ("En línea", color(&c.green, 0.85))
    } else if state.history.is_empty() {
        ("Esperando", ink.muted.clone())
    } else {
        ("Sin conexión", ink.critical.clone())
    };
    fill(rect(421., 36., 6., 6.), &dot, 3.);
    text(status, rect(434., 31., 86., 17.), 11., &ink.primary);
    if sample.is_some() {
        ink.label(&format!("Leído {}", state.updated), 434., 47., 86.);
    }
    ink.divider(86.);
}

pub fn panel(state: &State) {
    use std::fmt::Write as _;

    let c = &state.config;
    let ink = PanelInk::new(c);
    fill(
        rect(0., 0., WIDTH, height(c)),
        &color(&c.background, 0.98),
        0.,
    );
    ink.divider(height(c) - FOOTER_HEIGHT);
    if state.kind == Some(ServerKind::OpenAI) {
        catalog_panel(state, &ink);
        return;
    }

    let sample = state.sample.as_ref();
    let n = |key: &str| sample.map_or(-1., |s| s.n(key));
    let s = |key: &str| sample.map_or_else(|| "--".into(), |s| s.s(key));
    let detail = if sample.is_some() {
        let mut detail = format!("Cada {} s", c.open_interval);
        if n("/uptime") >= 0. {
            let _ = write!(detail, " · Activo {}", uptime(n("/uptime")));
        }
        let tailscale = s("/tailscale/ips/0");
        if tailscale != "--" {
            let _ = write!(detail, " · Tailscale {tailscale}");
        }
        detail
    } else {
        state.error.clone()
    };
    header(state, &ink, "Telemetría Kairos", "Kairos", &detail);

    let gpu = n("/gpu/0/utilization");
    let gpu_temp = n("/gpu/0/temperature");
    let gpu_watts = n("/gpu/0/powerDraw");
    let gpu_details = match (gpu_temp >= 0., gpu_watts >= 0.) {
        (true, true) => format!("{} °C · {gpu_watts:.1} W", decimal(gpu_temp)),
        (true, false) => format!("{} °C", decimal(gpu_temp)),
        (false, true) => format!("{gpu_watts:.1} W"),
        (false, false) => String::new(),
    };
    let mem = n("/memory/percent");
    let mem_used = n("/memory/used");
    let mem_total = n("/memory/total");
    let ram = if mem_used >= 0. && mem_total >= 0. {
        format!("{} de {}", gib(mem_used), gib(mem_total))
    } else {
        gib(mem_used)
    };
    let swap = n("/memory/swapPercent");
    let swap = if swap >= 0. {
        format!("Swap {}", percent(swap))
    } else {
        String::new()
    };
    let tps = sample.map_or(-1., |s| s.tps);
    let peak = n("/vllmThroughput/maxTps");
    let svc = sample.map(Sample::active_service);
    let throughput_detail = if svc.and_then(|v| v["running"].as_bool()) == Some(false) {
        "Servicio detenido".into()
    } else if n("/vllmThroughput/running") >= 0. && n("/vllmThroughput/waiting") >= 0. {
        format!(
            "{} activas · {} en cola",
            decimal(n("/vllmThroughput/running")),
            decimal(n("/vllmThroughput/waiting"))
        )
    } else {
        String::new()
    };
    let peak_detail = if peak >= 0. {
        format!("Pico {}", compact(peak))
    } else {
        String::new()
    };
    let alerts = sample.map_or([AlertLevel::Normal; 3], |s| s.bar_alerts(c));
    let meter = ink.primary.colorWithAlphaComponent(0.5);
    let column = CONTENT / 3.;
    for (i, (title, value, fraction, detail, subdetail)) in [
        (
            "GPU",
            percent(gpu),
            gpu / 100.,
            s("/gpu/0/name"),
            gpu_details,
        ),
        ("RAM", percent(mem), mem / 100., ram, swap),
        (
            "Tokens/s",
            compact(tps),
            if peak > 0. { tps / peak } else { 0. },
            throughput_detail,
            peak_detail,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = INSET + i as f64 * column;
        let w = column - 12.;
        ink.label(title, x, 102., w);
        text(
            shown(&value),
            rect(x, 120., w, 40.),
            30.,
            ink.value(alerts[i]),
        );
        fill(rect(x, 161., w, 3.), &ink.rule, 1.5);
        if fraction > 0. {
            fill(rect(x, 161., w * fraction.min(1.), 3.), &meter, 1.5);
        }
        if detail != "--" {
            ink.label(&detail, x, 173., w);
        }
        if !subdetail.is_empty() {
            ink.label(&subdetail, x, 190., w);
        }
    }

    ink.divider(218.);
    text(
        "Inferencia",
        rect(INSET, 228., 292., 20.),
        14.,
        &ink.primary,
    );
    text("Sistema", rect(324., 228., 196., 20.), 14., &ink.primary);
    let mut model = s("/vllmThroughput/model");
    if model == "--"
        && let Some(svc) = svc
    {
        model = string(&svc["model"]);
    }
    ink.stat("Modelo", shown(&model), INSET, 250., 292.);
    let context = svc.map_or(-1., |v| number(&v["maxModelLen"]));
    let context = if context > 0. {
        format!("{} tokens", compact(context))
    } else {
        "—".into()
    };
    ink.stat("Contexto", &context, INSET, 283., 76.);
    let consumers = sample.map_or_else(|| "—".into(), Sample::consumers);
    ink.stat("Consumidores", shown(&consumers), 111., 283., 201.);

    let cpu = percent(n("/cpu/percent"));
    let disk = sample
        .and_then(|s| s.data["disk"].as_array())
        .and_then(|a| a.iter().find(|v| v["mount"] == "/"))
        .map(|v| percent(number(&v["percent"])))
        .unwrap_or("--".into());
    let load = n("/cpu/load/0");
    let load = if load >= 0. {
        format!("{load:.2} / {}", decimal(n("/cpu/count")))
    } else {
        "—".into()
    };
    let rx = rate(n("/network/rxPerSec"));
    let tx = rate(n("/network/txPerSec"));
    ink.stat("CPU", shown(&cpu), 324., 250., 88.);
    ink.stat("Carga / CPU", &load, 432., 250., 88.);
    ink.stat("Disco /", shown(&disk), 324., 283., 88.);
    let temperature = n("/temperature/max");
    let temp = if temperature >= 0. {
        format!("{} °C", decimal(temperature))
    } else {
        "—".into()
    };
    ink.label("Temperatura", 432., 283., 88.);
    text(
        &temp,
        rect(432., 298., 88., 18.),
        12.,
        ink.value(AlertLevel::for_value(
            temperature,
            c.temp_warn,
            c.temp_danger,
        )),
    );
    ink.label("Red · B/s", 324., 319., 69.);
    text(
        &format!("↓ {}   ↑ {}", shown(&rx), shown(&tx)),
        rect(394., 318., 126., 18.),
        11.,
        &ink.primary,
    );

    if c.graph {
        history_panel(state, &ink);
    }
    gpt_panel(
        state,
        &ink,
        CHARTS_Y + if c.graph { HISTORY_HEIGHT } else { 0. },
    );
}

fn history_panel(state: &State, ink: &PanelInk) {
    let y = CHARTS_Y;
    ink.divider(y);
    text(
        "Historial de tokens/s",
        rect(INSET, y + 9., 210., 20.),
        14.,
        &ink.primary,
    );
    let peak = state.history.iter().map(|v| v.1).fold(-1., f64::max);
    if peak < 0. {
        ink.label("Sin lecturas", INSET, y + 34., CONTENT);
        return;
    }
    if state.history.len() == 1 {
        ink.label("Una lectura · esperando más datos", INSET, y + 34., CONTENT);
        return;
    }
    let seconds = state
        .history
        .front()
        .zip(state.history.back())
        .map_or(0, |(a, b)| b.0.duration_since(a.0).as_secs());
    let caption = format!("Últimos {seconds} s · máx. {}", compact(peak));
    ink.label(&caption, 323., y + 12., 197.);
    let count = state.history.len() as f64;
    let gap = 2.0_f64.min(125. / count);
    let width = (CONTENT - gap * (count - 1.)) / count;
    let base = y + 64.;
    let bars = ink.primary.colorWithAlphaComponent(0.55);
    fill(rect(INSET, base, CONTENT, 1.), &ink.rule, 0.);
    for (i, (_, value)) in state.history.iter().enumerate() {
        if *value >= 0. {
            let h = (29. * (value / peak.max(1.))).max(2.);
            fill(
                rect(INSET + i as f64 * (width + gap), base - h, width, h),
                &bars,
                1.,
            );
        }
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
    ink.divider(y);
    text(
        "GPT / Codex · uso semanal",
        rect(INSET, y + 11., 360., 20.),
        14.,
        &ink.primary,
    );
    let Some(weekly) = usage::weekly(data).filter(|_| used >= 0.) else {
        ink.label(usage::reason(data), INSET, y + 39., CONTENT);
        ink.label("Consulta Uso en Kairos Dash.", INSET, y + 58., CONTENT);
        return;
    };
    let real = ink.value(AlertLevel::for_value(used, 70., 90.));
    text(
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
    let rail_y = y + 59.;
    let pace = usage::pace(data, now);
    let actual = pace.as_ref().map_or(used.clamp(0., 100.), |p| p.real);
    fill(rect(INSET, rail_y, CONTENT, 10.), &ink.rule, 4.);
    if actual > 0. {
        fill(
            rect(INSET, rail_y, CONTENT * actual / 100., 10.),
            &real.colorWithAlphaComponent(0.55),
            4.,
        );
    }
    let Some(pace) = pace else {
        ink.label("Sin ritmo proporcional disponible", INSET, y + 83., CONTENT);
        return;
    };
    let delta = pace.real - pace.limit;
    let accent = color("#E6A66C", 1.);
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
                10.,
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
                rect(INSET + CONTENT * end / 100., rail_y, 1., 10.),
                &ink.muted,
                0.,
            );
        }
        let start = INSET + CONTENT * begin / 100.;
        let span = CONTENT * (end - begin) / 100.;
        if span >= 20. {
            text(
                day["weekday"].as_str().unwrap_or(""),
                rect(start + 3., y + 74., span - 6., 15.),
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
            rect(INSET + (CONTENT - 2.) * value / 100., rail_y - 3., 2., 16.),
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
    ink.label(
        &format!("{verdict}: {:.1} puntos", delta.abs()),
        323.,
        y + 94.,
        197.,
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
        "API compatible con OpenAI",
        "Servidor de modelos",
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
        text(model, rect(INSET, y, CONTENT, 20.), 13., &ink.primary);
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
    let names = if catalog {
        ["cube", "", "", ""]
    } else {
        ["cpu", "memorychip", "bolt.fill", "sparkle"]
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
    for metric in c.bar_order {
        let i = metric.index();
        if !enabled[i] {
            continue;
        }
        let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(names[i]),
            None,
        );
        let (w, h) = symbol
            .as_ref()
            .map(|symbol| {
                let size = symbol.size();
                let scale = (9. / size.width).min(9. / size.height);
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
        let gap = if symbol.is_some() { 1. } else { 0. };
        items.push((
            symbol,
            w,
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
    let alpha = if state.sample.is_some() { 1. } else { 0.4 };
    let ink = NSColor::blackColor().colorWithAlphaComponent(alpha);
    let mut alerts = Vec::new();
    let mut x = 0.;
    for (index, (symbol, w, h, value, tw, actual_width, gap, level)) in items.iter().enumerate() {
        if index > 0 {
            x += ITEM_GAP;
        }
        if let Some(symbol) = symbol {
            unsafe {
                symbol.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    rect(x, (18. - h) / 2., *w, *h),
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
    #[allow(deprecated)]
    image.unlockFocus();
    image.setTemplate(true);
    BarArtwork { image, alerts }
}
