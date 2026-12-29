//! Read-only projection of Dash's controller and the independent media probes.
use crate::model::{Sample, number};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Active,
    Manual,
    Starting,
    Stopping,
    Protected,
    Observing,
    Simulation,
    Inactive,
    Lost,
    Unknown,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Activo",
            Self::Manual => "Gestión manual",
            Self::Starting => "Iniciando",
            Self::Stopping => "Cerrando",
            Self::Protected => "Protegido",
            Self::Observing => "Solo observación",
            Self::Simulation => "Simulación",
            Self::Inactive => "Inactivo",
            Self::Lost => "Sin señal",
            Self::Unknown => "Sin datos",
        }
    }
    pub fn active(self) -> bool {
        matches!(self, Self::Active | Self::Manual)
    }
}
impl Sample {
    pub fn creative_mode(&self) -> Mode {
        let c = &self.data["creative"];
        if c["version"] != 1 {
            return Mode::Unknown;
        }
        let elapsed = self.age_ms();
        let cadence = number(&c["monitor"]["cadence"]);
        let age = number(&c["ageMs"]);
        if elapsed + number(&c["transportAgeMs"]).max(0.) >= 6500.
            || (cadence > 0. && (age < 0. || age + elapsed > 2. * cadence + 1500.))
            || c["state"] == "lost"
        {
            return Mode::Lost;
        }
        if c["preview"] == true || c["effective"] == "simulation" {
            return Mode::Simulation;
        }
        if c["incident"] == true {
            return Mode::Protected;
        }
        if c["stopping"] == true {
            return Mode::Stopping;
        }
        match c["state"].as_str() {
            Some("inactive") => Mode::Inactive,
            Some("starting") => Mode::Starting,
            Some("protected") => Mode::Protected,
            Some("observe") => Mode::Observing,
            Some("active" | "manual")
                if c["effective"] == "creative" && c["requested"]["active"] != false =>
            {
                if c["state"] == "manual" {
                    Mode::Manual
                } else {
                    Mode::Active
                }
            }
            _ => Mode::Unknown,
        }
    }

    pub fn tools(&self, mode: Mode) -> [String; 3] {
        let c = &self.data["creative"];
        let glimmer = match mode {
            Mode::Lost | Mode::Unknown | Mode::Simulation => mode.label(),
            Mode::Protected => "Revisar incidente",
            _ => phase(&c["glimmer"]),
        };
        let av = &self.data["audiovisual"];
        let age = self.age_ms();
        let voice = &av["voice"];
        let voice = if fresh(voice, age) {
            let mut label = phase(&voice["phase"]).to_owned();
            match voice["device"].as_str() {
                Some("cuda") => label.push_str(" · GPU"),
                Some("cpu") => label.push_str(" · CPU"),
                _ => {}
            }
            label
        } else {
            "Sin datos".into()
        };
        [glimmer.into(), comfy(&av["comfy"], age), voice]
    }
}

pub fn fresh(v: &Value, elapsed: f64) -> bool {
    let age = number(&v["ageMs"]);
    age >= 0. && age + elapsed < number(&v["ttlMs"])
}
fn phase(v: &Value) -> &'static str {
    match v.as_str() {
        Some("off") => "Apagado",
        Some("idle") => "En reposo",
        Some("ready") => "Disponible",
        Some("loading" | "starting") => "Cargando",
        Some("generating" | "working") => "Generando",
        Some("queued" | "waiting") => "En espera",
        Some("draining" | "releasing") => "Liberando",
        Some("failed" | "error") => "Error",
        Some("suspended") => "Suspendido",
        Some("absent") => "No instalado",
        _ => "Sin datos",
    }
}
fn comfy(entries: &Value, elapsed: f64) -> String {
    // Prefer a busy port over an idle one. Never count jobs from expired probes.
    let probes = entries
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| fresh(v, elapsed));
    let mut pending = 0u64;
    let mut running = 0u64;
    let mut best = None;
    let mut priority = 0;
    for v in probes {
        let rank = match v["phase"].as_str() {
            Some("working") => 5,
            Some("queued") => 4,
            Some("error") => 3,
            Some("idle" | "ready" | "loading") => 2,
            Some("off") => 1,
            _ => 0,
        };
        if rank >= 4 {
            running = running.saturating_add(v["running"].as_u64().unwrap_or(0));
            pending = pending.saturating_add(v["pending"].as_u64().unwrap_or(0));
        }
        if rank > priority {
            best = Some(v);
            priority = rank;
        }
    }
    let Some(v) = best else {
        return "Sin datos".into();
    };
    let label = if running > 1 {
        format!("{running} en curso")
    } else if priority == 5 {
        match v["kinds"]
            .as_array()
            .filter(|a| a.len() == 1)
            .and_then(|a| a[0].as_str())
        {
            Some("image") => "Imagen",
            Some("video") => "Vídeo",
            Some("audio") => "Audio",
            _ => "Generando",
        }
        .into()
    } else {
        phase(&v["phase"]).into()
    };
    if pending > 0 {
        if priority == 4 {
            return format!("{pending} en cola");
        }
        return format!("{label} · {pending} en cola");
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn stale_preview_and_incident_are_not_active() {
        let mut s=Sample::parse(br#"{"memory":{"percent":27},"creative":{"version":1,"requested":{"active":true},"state":"active","effective":"creative","preview":true}}"#,"auto").unwrap();
        assert_eq!(s.creative_mode(), Mode::Simulation);
        s.data["creative"]["preview"] = false.into();
        s.data["creative"]["incident"] = true.into();
        assert_eq!(s.creative_mode(), Mode::Protected);
        s.data["creative"]["incident"] = false.into();
        s.data["creative"]["transportAgeMs"] = 6500.into();
        assert_eq!(s.creative_mode(), Mode::Lost);
        s.data["creative"]["transportAgeMs"] = 0.into();
        s.data["creative"]["monitor"] = json!({"cadence":1000});
        s.data["creative"]["ageMs"] = 4000.into();
        assert_eq!(s.creative_mode(), Mode::Lost);
    }
    #[test]
    fn media_is_independent_and_expired_counts_are_excluded() {
        let mut s = Sample::parse(br#"{"memory":{"percent":27}}"#, "auto").unwrap();
        s.data["audiovisual"] = json!({
            "comfy":[{"phase":"working","ageMs":7000,"ttlMs":6500,"running":2,"pending":9},
                     {"phase":"working","ageMs":10,"ttlMs":8000,"running":1,"pending":3,"kinds":["video"]}],
            "voice":{"phase":"generating","device":"cuda","ageMs":0,"ttlMs":6500}
        });
        assert_eq!(
            s.tools(s.creative_mode()),
            ["Sin datos", "Vídeo · 3 en cola", "Generando · GPU"]
        );
        assert_eq!(comfy(&s.data["audiovisual"]["comfy"], 7990.), "Sin datos");
        s.data["audiovisual"]["comfy"][0]["ageMs"] = 0.into();
        assert_eq!(s.tools(Mode::Inactive)[1], "3 en curso · 12 en cola");
    }
}
