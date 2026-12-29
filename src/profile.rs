//! Readiness checks follow Dash's profile indicator, not configured model names.
use crate::model::Sample;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Ultra,
    Max,
    Pro,
    Creative,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    conflict: bool,
    pub idle_models: Option<Box<[Option<&'static str>; 6]>>,
    pub active: Option<Profile>,
    pub detail: Option<String>,
}
impl Status {
    fn message(label: &str) -> Self {
        Self {
            idle_models: None,
            conflict: false,
            active: None,
            detail: Some(label.into()),
        }
    }
    fn confirmed(profile: Profile, name: &str) -> Self {
        Self {
            idle_models: None,
            conflict: false,
            active: Some(profile),
            detail: Some(name.into()),
        }
    }
    pub fn parse(data: &Value) -> Self {
        use Profile::*;
        let family = data["activeFamily"].as_str().unwrap_or("");
        if family == "conflict" {
            return Self {
                conflict: true,
                ..Self::message("Conflicto de motores")
            };
        }
        if data["transition"] == true {
            let target = &data["transitionTarget"];
            let action = if target["action"] == "stop" {
                "Deteniendo"
            } else {
                "Cambiando"
            };
            return Self::message(&format!(
                "{action} · {}",
                target["name"].as_str().unwrap_or("modelo")
            ));
        }
        let observed = &data["observedRuntime"];
        let runtime = &observed["runtime"];
        if runtime["container"] == "kairos-hy41-trial" && runtime["ready"] == true {
            return Self::message("Prueba aislada · Hy4.1 Flash");
        }
        let (profile, service, name) = match family {
            "none" => {
                let mut status = Self::message("Sin modelo activo");
                let models = [
                    (data["ultra"]["available"] == true).then_some("DeepSeek"),
                    (data["hy41"]["prepared"] == true).then_some("Hy4.1 Flash"),
                    (data["nemo"]["prepared"] == true).then_some("Mistral 5"),
                    data["flashNext"]["modes"]
                        .as_array()
                        .filter(|v| !v.is_empty())
                        .map(|_| "Qwen 3.8 Flash Next"),
                    (data["glimmer"]["prepared"] == true).then_some("Glimmer 1.5"),
                    (data["qwen4"]["prepared"] == true).then_some("Qwen 4"),
                ];
                if models.iter().any(Option::is_some) {
                    status.idle_models = Some(Box::new(models));
                }
                return status;
            }
            "ultra" if data["ultra"]["active"] == true => {
                let name = data["ultra"]["label"]
                    .as_str()
                    .or_else(|| data["ultra"]["model"].as_str())
                    .unwrap_or("ULTRA");
                return Self::confirmed(Ultra, name.trim_start_matches("ULTRA · "));
            }
            "flash-next" if observed["state"] == "ready" && runtime["family"] == family => {
                return Self::confirmed(Max, "Qwen 3.8 Flash Next");
            }
            "hy41" => (Ultra, &data["hy41"], "Hy4.1 Flash"),
            "nemochonk-b" => (Max, &data["nemo"], "Mistral 5 · NemoChonk"),
            "glimmer-max" => (Pro, &data["glimmer"], "Glimmer 1.5"),
            "qwen4" => (Pro, &data["qwen4"], "Qwen 4"),
            _ => return Self::default(),
        };
        let engine = if family == "qwen4" {
            &service["actual"]
        } else {
            service
        };
        if engine["running"] != true {
            Self::default()
        } else if engine["ready"] != true {
            Self::message(&format!("Cargando · {name}"))
        } else if service["routerReady"] != true {
            Self::message(&format!("Sin ruta · {name}"))
        } else {
            Self::confirmed(profile, name)
        }
    }
}

impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ultra => "ULTRA",
            Self::Max => "MAX",
            Self::Pro => "PRO",
            Self::Creative => "CREATIVO",
        }
    }
}

impl Sample {
    pub fn media_only(&self) -> bool {
        self.profile() == Some(Profile::Creative)
            && self.data["creative"]["verified"] != true
            && matches!(
                self.data["creative"]["glimmer"].as_str(),
                Some("off" | "waiting" | "suspended" | "failed")
            )
            && self.tps <= 0.
    }
    pub fn profile(&self) -> Option<Profile> {
        if self.family.conflict {
            return None;
        }
        if self.creative_mode().active() {
            return Some(Profile::Creative);
        }
        self.family.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Profile::*;
    use serde_json::json;
    #[test]
    fn families_require_their_own_readiness_signals() {
        for (family, key, profile) in [
            ("hy41", "hy41", Ultra),
            ("nemochonk-b", "nemo", Max),
            ("glimmer-max", "glimmer", Pro),
            ("qwen4", "qwen4", Pro),
        ] {
            let mut family_data = json!({"activeFamily":family});
            let engine = json!({"running":true,"ready":true});
            if family == "qwen4" {
                family_data[key]["actual"] = engine;
            } else {
                family_data[key] = engine;
            }
            assert_eq!(Status::parse(&family_data).active, None);
            family_data[key]["routerReady"] = true.into();
            assert_eq!(Status::parse(&family_data).active, Some(profile));
            family_data["transition"] = true.into();
            assert_eq!(Status::parse(&family_data).active, None);
        }
        let mut f =
            json!({"activeFamily":"ultra","ultra":{"label":"ULTRA · DeepSeek","active":true}});
        let status = Status::parse(&f);
        assert_eq!(status.active, Some(Ultra));
        assert_eq!(status.detail.as_deref(), Some("DeepSeek"));
        f["ultra"]["active"] = false.into();
        assert_eq!(Status::parse(&f).active, None);
        let mut f = json!({"activeFamily":"flash-next","observedRuntime":{"state":"ready","runtime":{"family":"flash-next"}}});
        assert_eq!(Status::parse(&f).active, Some(Max));
        f["observedRuntime"]["state"] = "ambiguous".into();
        assert_eq!(Status::parse(&f).active, None);
    }
    #[test]
    fn idle_catalog_does_not_activate_a_prepared_profile() {
        let status = Status::parse(
            &json!({"activeFamily":"none","hy41":{"prepared":true},"qwen4":{"prepared":false}}),
        );
        assert_eq!(status.active, None);
        assert_eq!(
            status
                .idle_models
                .unwrap()
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
            ["Hy4.1 Flash"]
        );
    }

    #[test]
    fn glimmer_does_not_imply_creative() {
        let mut s=Sample::parse(br#"{"memory":{"percent":30},"modelFamilies":{"activeFamily":"glimmer-max","glimmer":{"running":true,"ready":true,"routerReady":true}},"creative":{"version":1,"state":"inactive","glimmer":"ready","requested":{"active":true}}}"#,"auto").unwrap();
        assert_eq!(s.profile(), Some(Pro));
        s.data["creative"]["state"] = "active".into();
        s.data["creative"]["effective"] = "creative".into();
        assert_eq!(s.profile(), Some(Creative));
        assert!(!s.media_only());
        s.data["creative"]["glimmer"] = "off".into();
        assert!(s.media_only());
        s.family = Status::parse(&json!({"activeFamily":"conflict"}));
        assert_eq!(s.profile(), None);
    }
}
