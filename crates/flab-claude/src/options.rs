//! Mode, model and effort, as ACP's config options.

use serde_json::{Value, json};

/// The mode in which Claude Code asks about nothing.
pub const BYPASS: &str = "bypassPermissions";

const PLAN: &str = "plan";

/// Those of Claude Code 2.1.358, which it can't be asked for. Not every session takes each one, see
/// [`Options::takes`]. The value, the name, and for Flab how
/// much it asks, where that can be said in one of its words.
const MODES: [(&str, &str, Option<&str>); 6] = [
    ("default", "Ask", Some("changes")),
    ("acceptEdits", "Accept edits", Some("files")),
    (PLAN, "Plan", Some("plan")),
    ("auto", "Auto", None),
    ("dontAsk", "Don't ask, refuse", Some("refuses")),
    (BYPASS, "Full access", Some("never")),
];

/// Those that it has with every model: what `claude` calls each, its name for people, what it does,
/// and how much it asks.
pub fn usual_modes() -> impl Iterator<
    Item = (
        &'static str,
        &'static str,
        Option<&'static str>,
        Option<&'static str>,
    ),
> {
    let all = MODES.into_iter().filter(|(mode, ..)| *mode != "auto");
    all.map(|(mode, name, asks)| (mode, name, does(mode), asks))
}

/// What Claude Code does in a mode of which Flab has no words for how much it asks.
fn does(mode: &str) -> Option<&'static str> {
    match mode {
        "auto" => Some("Claude Code decides by itself what it may do without you"),
        _ => None,
    }
}

/// What Claude Code does after plan mode, for the person who decides about the plan.
pub fn after_plan(mode: &str) -> String {
    match mode {
        "default" => "then asks before changes".to_owned(),
        "acceptEdits" => "then changes files without asking, as before".to_owned(),
        BYPASS => "then has full access again, and asks nothing".to_owned(),
        mode => {
            let name = MODES.iter().find(|(value, ..)| *value == mode);
            let name = name.map_or(mode, |(_, name, _)| *name);
            format!("goes on in the mode “{name}”, as before")
        }
    }
}

/// What the session uses now.
#[derive(Default)]
pub struct Options {
    /// As `claude` listed them.
    pub models: Vec<Value>,
    pub mode: String,
    /// The conversation had a mode before this process, which needn't be the one that the process
    /// begins in. That is so for each session that is loaded again, and for a new one if Flab says
    /// it.
    had_mode: bool,
    /// The mode is only the one in which the process of such a conversation began.
    is_foreign: bool,
    /// The one before plan mode, which comes back after it. In such a conversation, it is one that
    /// was set or taken in this process.
    before_plan: Option<String>,
    /// `claude` was started so that it takes the mode that asks nothing, without beginning in it.
    may_ask_nothing: bool,
    /// It takes that mode, because of that or of the person's own settings, and no settings switch
    /// it off.
    bypass: bool,
    /// The mode that the person's own settings or their organisation's name, and not those of a
    /// project.
    pub own_mode: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// An API key is used, so the person pays for what is used.
    pub paid: bool,
}

impl Options {
    pub fn of(had_mode: bool, may_ask_nothing: bool) -> Self {
        Self {
            had_mode,
            may_ask_nothing,
            ..Self::default()
        }
    }

    /// `claude` was started without that after all.
    pub fn asks_as_ever(&mut self) {
        self.may_ask_nothing = false;
    }

    pub fn list(&self) -> Value {
        let modes = MODES
            .iter()
            .filter(|(value, ..)| *value == self.mode || self.takes(value));
        let modes = modes.map(|&(value, name, asks)| {
            let mut about = json!({});
            if let Some(asks) = asks {
                about["flab/asks"] = asks.into();
            }
            if value == "auto" {
                about["flab/alone"] = true.into();
            }
            if self.paid {
                about["flab/paidByUse"] = true.into();
            }
            json!({"value": value, "name": name, "description": does(value), "_meta": about})
        });
        let mut all = vec![option("mode", "Mode", &self.mode, modes.collect())];
        let mut model = self.model.as_deref().unwrap_or("default");
        // `default` leads to a model that is listed by its own name too, as `claude` says with the
        // model behind each. Both would be one model twice, unless `default` is what was chosen.
        let resolved = |value: &str| {
            let mut all = self.models.iter();
            let one = all.find(|one| one["value"] == value)?;
            one["resolvedModel"].as_str()
        };
        let twin = resolved("default").and_then(|behind| {
            let mut others = self.models.iter();
            let other =
                others.find(|one| one["value"] != "default" && one["resolvedModel"] == behind)?;
            other["value"].as_str()
        });
        if self.model.is_none() {
            model = twin.unwrap_or(model);
        }
        let models = self.models.iter().filter_map(|one| {
            let value = one["value"].as_str()?;
            if value == "default" && twin.is_some() && model != value {
                return None;
            }
            let name = one["displayName"].as_str().unwrap_or(value);
            let description = one["description"].as_str().map(without_price);
            let mut about = json!({});
            // ACP has only those of the one that is used.
            if let Some(levels) = one["supportedEffortLevels"].as_array() {
                about["flab/efforts"] = levels.clone().into();
            }
            Some(json!({"value": value, "name": name, "description": description, "_meta": about}))
        });
        all.push(option("model", "Model", model, models.collect()));
        let levels = self
            .known_model()
            .and_then(|one| one["supportedEffortLevels"].as_array());
        if let (Some(effort), Some(levels)) = (&self.effort, levels) {
            let levels = levels.iter().filter_map(Value::as_str);
            let levels = levels.map(|level| json!({"value": level, "name": level}));
            all.push(option("effort", "Effort", effort, levels.collect()));
        }
        all.into()
    }

    /// The one that is used, as `claude` listed it.
    fn known_model(&self) -> Option<&Value> {
        let model = self.model.as_deref().unwrap_or("default");
        let mut models = self.models.iter();
        models.find(|one| one["value"] == model || one["resolvedModel"] == model)
    }

    /// Whether `claude` takes this mode now, as far as it says so before.
    fn takes(&self, mode: &str) -> bool {
        match mode {
            BYPASS => self.bypass,
            "auto" => self
                .known_model()
                .is_none_or(|model| model["supportsAutoMode"] == true),
            _ => true,
        }
    }

    /// The mode in which `claude` says that it begins.
    pub fn begins_in(&mut self, mode: String) {
        self.bypass = mode == BYPASS || self.may_ask_nothing;
        self.is_foreign = self.had_mode;
        self.mode = mode;
    }

    /// A session that was in plan mode begins in it again after a restart, whatever the settings
    /// say, and still takes the mode of the settings. `claude` follows one that asks nothing only
    /// in the person's own settings, and only if those of the project name no other. Whoever switches
    /// that mode off has the last word, whichever settings say so.
    pub fn read(&mut self, settings: &Value) {
        let default = |of: &Value| of["permissions"]["defaultMode"] == BYPASS;
        let sources = || settings["sources"].as_array().into_iter().flatten();
        let own = sources().any(|one| one["source"] == "userSettings" && default(&one["settings"]));
        let off = &settings["effective"]["permissions"]["disableBypassPermissionsMode"];
        if off == "disable" {
            self.bypass = false;
        } else if self.mode == PLAN && own && default(&settings["effective"]) {
            self.bypass = true;
        }
        // They come from the one that counts least to the one that counts most.
        let mut named = sources()
            .filter(|one| one["source"] != "projectSettings" && one["source"] != "localSettings")
            .filter_map(|one| one["settings"]["permissions"]["defaultMode"].as_str());
        // `manual` is another name of it in the settings.
        self.own_mode = named.next_back().map(|mode| match mode {
            "manual" => "default".to_owned(),
            mode => mode.chars().take(100).collect(),
        });
    }

    /// The mode that comes after plan mode: the one before it, if `claude` still takes that.
    pub fn after_plan(&self) -> String {
        let before = self.before_plan.clone().filter(|mode| self.takes(mode));
        before.unwrap_or_else(|| "default".to_owned())
    }

    /// Takes over the model that `claude` says it uses, by the name that it lists it under. It says
    /// the full one, such as `claude-opus-5-6`, which would be one more to choose from, with a name
    /// that no person uses. `default` doesn't say which model it is, so it counts only if no other
    /// one leads there.
    pub fn uses(&mut self, model: Option<String>) {
        self.model = model.map(|model| {
            let same = self.models.iter().filter(|one| {
                one["value"] == model.as_str() || one["resolvedModel"] == model.as_str()
            });
            let names = same.filter_map(|one| one["value"].as_str());
            let best = names.min_by_key(|&name| (name != model, name == "default"));
            best.map(str::to_owned).unwrap_or(model)
        });
    }

    /// The request to `claude` that sets one of them.
    pub fn request(name: &str, value: &str) -> Option<Value> {
        Some(match name {
            "mode" => json!({"subtype": "set_permission_mode", "mode": value}),
            "model" => json!({"subtype": "set_model", "model": value}),
            "effort" => {
                json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": value}})
            }
            _ => return None,
        })
    }

    pub fn now_in(&mut self, mode: String) {
        if mode == PLAN && self.mode != PLAN {
            let before = Some(std::mem::take(&mut self.mode));
            self.before_plan = before.filter(|one| !one.is_empty() && !self.is_foreign);
        }
        self.is_foreign = false;
        self.mode = mode;
    }

    /// Takes over what was set. `claude` names the mode that it uses then.
    pub fn set(&mut self, name: &str, value: String, response: &Value) {
        match name {
            "mode" => {
                let mode = response["mode"].as_str().map_or(value, str::to_owned);
                self.now_in(mode);
            }
            "model" => self.model = Some(value),
            _ => self.effort = Some(value),
        }
    }
}

/// Without what a token costs, which Flab shows to nobody: the parts between ` · ` that are a price
/// as `claude` writes it. In any other form, the description stays as it is.
fn without_price(description: &str) -> String {
    let parts = description.split(" · ").filter(|part| !is_price(part));
    parts.collect::<Vec<_>>().join(" · ")
}

/// `$4/$20 per Mtok`, also with `($0.50/$2.50 for prompts over 100k)` after it.
fn is_price(part: &str) -> bool {
    let amount = |one: &str| {
        let digits = one.strip_prefix('$').unwrap_or_default();
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    let both = |two: &str| {
        two.split_once('/')
            .is_some_and(|(read, written)| amount(read) && amount(written))
    };
    let longer = |rest: &str| {
        let inside = rest
            .strip_prefix(" (")
            .and_then(|rest| rest.strip_suffix(')'));
        let other = inside.and_then(|inside| inside.split_once(" for prompts over "));
        other.is_some_and(|(prices, _)| both(prices))
    };
    part.split_once(" per Mtok")
        .is_some_and(|(prices, rest)| both(prices) && (rest.is_empty() || longer(rest)))
}

/// With the current value among the choices, also if it is none of them, such as the full name of a
/// model.
fn option(id: &str, name: &str, current: &str, mut choices: Vec<Value>) -> Value {
    if !choices.iter().any(|choice| choice["value"] == current) {
        choices.push(json!({"value": current, "name": current}));
    }
    json!({"id": id, "name": name, "type": "select", "currentValue": current, "options": choices})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Claude Code lists them, with what is used here.
    fn model(value: &str, resolved: &str, levels: &[&str]) -> Value {
        json!({"value": value, "resolvedModel": resolved, "displayName": value,
            "supportedEffortLevels": levels})
    }

    /// The one that counts, what can be chosen, and the levels of effort.
    fn shown(options: &Options) -> (String, Vec<String>, Vec<String>) {
        let all = options.list();
        let values = |at: usize| {
            let choices = all[at]["options"].as_array().into_iter().flatten();
            let values = choices.filter_map(|one| one["value"].as_str());
            values.map(str::to_owned).collect()
        };
        let current = all[1]["currentValue"].as_str().unwrap().to_owned();
        (current, values(1), values(2))
    }

    #[test]
    fn the_model_that_claude_says_it_uses_is_named_as_it_lists_it() {
        let default = model("default", "claude-opus-5-6", &["low"]);
        let opus = model("opus", "claude-opus-5-6", &["high"]);
        let sonnet = model("sonnet", "claude-sonnet-5-6", &["max"]);
        let full = [default.clone(), opus.clone(), sonnet.clone()];
        let alone = [default, sonnet];
        for (models, said, current, level) in [
            // `default` doesn't say which model it is, so another one with the same wins.
            (&full[..], "claude-opus-5-6", "opus", "high"),
            (&alone[..], "claude-opus-5-6", "default", "low"),
            (&full[..], "sonnet", "sonnet", "max"),
            (&full[..], "default", "default", "low"),
        ] {
            let mut options = Options {
                models: models.to_vec(),
                effort: Some(level.to_owned()),
                ..Options::default()
            };
            options.uses(Some(said.to_owned()));
            let mut values: Vec<_> = models.iter().map(|one| one["value"].clone()).collect();
            // `default` and `opus` are one model, which is offered once.
            if models.len() == 3 && current != "default" {
                values.retain(|value| value != "default");
            }
            let (now, choices, levels) = shown(&options);
            assert_eq!(
                (now.as_str(), levels),
                (current, vec![level.to_owned()]),
                "{said}"
            );
            assert_eq!(json!(choices), json!(values), "{said}: no other one");
        }

        // One that none leads to is one more, as it is called.
        let mut options = Options {
            models: full.to_vec(),
            ..Options::default()
        };
        options.uses(Some("claude-other".to_owned()));
        let (now, choices, _) = shown(&options);
        assert_eq!(now, "claude-other");
        assert_eq!(choices, ["opus", "sonnet", "claude-other"]);

        // What a person chose stays as it was sent, because Flab compares the two.
        options.set("model", "claude-opus-5-6".to_owned(), &Value::Null);
        assert_eq!(shown(&options).0, "claude-opus-5-6");
    }

    #[test]
    fn a_model_that_is_listed_twice_is_offered_once() {
        let default = model("default", "claude-opus-5-6", &[]);
        let opus = model("opus", "claude-opus-5-6", &[]);
        let mut options = Options {
            models: vec![default.clone(), opus],
            ..Options::default()
        };
        // Before anything says which one counts, it is the one that stays.
        assert_eq!(shown(&options).0, "opus");
        assert_eq!(shown(&options).1, ["opus"]);
        options.models = vec![default, model("sonnet", "claude-sonnet-5-6", &[])];
        assert_eq!(shown(&options).1, ["default", "sonnet"]);
    }

    /// The modes that can be chosen.
    fn modes(options: &Options) -> Vec<String> {
        let all = options.list();
        let choices = all[0]["options"].as_array().unwrap().iter();
        let values = choices.map(|one| one["value"].as_str().unwrap().to_owned());
        values.collect()
    }

    const ORDINARY: [&str; 5] = ["default", "acceptEdits", "plan", "auto", "dontAsk"];

    #[test]
    fn the_mode_that_asks_nothing_is_offered_where_the_session_began_in_it() {
        for mode in ORDINARY {
            let mut options = Options::default();
            options.begins_in(mode.to_owned());
            assert_eq!(modes(&options), ORDINARY, "{mode}");
        }
        let mut options = Options::default();
        options.begins_in(BYPASS.to_owned());
        for mode in ORDINARY {
            options.now_in(mode.to_owned());
            assert!(modes(&options).iter().any(|one| one == BYPASS), "{mode}");
        }
    }

    #[test]
    fn a_session_that_may_ask_nothing_begins_as_ever_and_takes_that_mode_unless_it_is_switched_off()
    {
        for mode in ORDINARY {
            for had_mode in [false, true] {
                let mut options = Options::of(had_mode, true);
                options.begins_in(mode.to_owned());
                options.read(&json!({"effective": {}, "sources": []}));
                assert_eq!(options.mode, mode);
                assert!(options.takes(BYPASS), "{mode}");

                // Also if the person's own settings begin in it, and whoever says so.
                let off = json!({"permissions":
                    {"defaultMode": BYPASS, "disableBypassPermissionsMode": "disable"}});
                let sources = json!([{"source": "userSettings", "settings": off}]);
                options.read(&json!({"effective": off, "sources": sources}));
                assert_eq!(modes(&options), ORDINARY, "{mode}");
            }
        }
        // One that `claude` refused to start with.
        let mut options = Options::of(false, true);
        options.asks_as_ever();
        options.begins_in("default".to_owned());
        assert_eq!(modes(&options), ORDINARY);
    }

    #[test]
    fn a_project_does_not_name_the_mode_of_the_person() {
        let names = |source: &str, mode: &str| json!({"source": source, "settings": {"permissions": {"defaultMode": mode}}});
        let (user, project) = (
            names("userSettings", "acceptEdits"),
            names("projectSettings", PLAN),
        );
        let (local, policy) = (
            names("localSettings", BYPASS),
            names("policySettings", "manual"),
        );
        let says_nothing = json!({"source": "policySettings", "settings": {}});
        for (sources, own) in [
            (vec![], None),
            (vec![&project, &local], None),
            (vec![&user, &project, &local], Some("acceptEdits")),
            (vec![&user, &project, &says_nothing], Some("acceptEdits")),
            (vec![&user, &project, &policy], Some("default")),
        ] {
            let mut options = Options::of(false, true);
            options.read(&json!({"effective": {}, "sources": sources}));
            assert_eq!(options.own_mode.as_deref(), own, "{sources:?}");
        }
    }

    #[test]
    fn a_session_that_goes_on_in_plan_mode_takes_the_mode_of_the_persons_settings() {
        let with = |mode: &str| json!({"permissions": {"defaultMode": mode}});
        let mut off = with(BYPASS);
        off["permissions"]["disableBypassPermissionsMode"] = "disable".into();
        for (begins, own, effective, takes) in [
            (PLAN, with(BYPASS), with(BYPASS), true),
            // The project's settings name another one.
            (PLAN, with(BYPASS), with("default"), false),
            // Only the project's settings ask for it.
            (PLAN, with(PLAN), with(BYPASS), false),
            (PLAN, with(BYPASS), off, false),
            // It would have begun in it, so something else holds it back.
            ("default", with(BYPASS), with(BYPASS), false),
        ] {
            let mut options = Options::default();
            options.begins_in(begins.to_owned());
            let sources = json!([{"source": "userSettings", "settings": own}]);
            options.read(&json!({"effective": effective, "sources": sources}));
            assert_eq!(options.takes(BYPASS), takes, "{begins} {own} {effective}");
            assert_eq!(options.after_plan(), "default");
        }
    }

    #[test]
    fn the_mode_that_a_process_begins_in_is_not_the_one_before_a_plan_if_there_was_another() {
        for mode in ["acceptEdits", "auto", "dontAsk", BYPASS] {
            for (had_mode, after) in [(false, mode), (true, "default")] {
                let mut options = Options::of(had_mode, false);
                options.begins_in(mode.to_owned());
                options.now_in(PLAN.to_owned());
                assert_eq!(options.after_plan(), after, "{mode}, had one: {had_mode}");

                // What is set from then on counts, also the same one.
                options.now_in(mode.to_owned());
                options.now_in(PLAN.to_owned());
                assert_eq!(options.after_plan(), mode, "had one: {had_mode}");
            }
        }
    }

    #[test]
    fn a_plan_in_which_a_process_begins_has_no_mode_before_it() {
        for had_mode in [false, true] {
            let mut options = Options::of(had_mode, false);
            options.begins_in(PLAN.to_owned());
            options.now_in(PLAN.to_owned());
            assert_eq!(options.after_plan(), "default", "had one: {had_mode}");
            // One that is set after it is the one before the next plan.
            options.now_in("acceptEdits".to_owned());
            options.now_in(PLAN.to_owned());
            assert_eq!(options.after_plan(), "acceptEdits", "had one: {had_mode}");
        }
    }

    #[test]
    fn auto_is_offered_where_the_model_has_it() {
        let mut can = model("new", "claude-new", &[]);
        can["supportsAutoMode"] = true.into();
        let mut options = Options {
            models: vec![can, model("old", "claude-old", &[])],
            ..Options::default()
        };
        options.begins_in("auto".to_owned());
        for (model, takes) in [("new", true), ("old", false), ("not listed", true)] {
            options.model = Some(model.to_owned());
            assert_eq!(options.takes("auto"), takes, "{model}");
            // The one that it is in is always there, with its name.
            assert_eq!(modes(&options), ORDINARY);
        }
        options.now_in(PLAN.to_owned());
        assert_eq!(options.after_plan(), "auto");
        options.model = Some("old".to_owned());
        assert_eq!(
            modes(&options),
            ["default", "acceptEdits", "plan", "dontAsk"]
        );
        assert_eq!(options.after_plan(), "default");
    }

    #[test]
    fn a_description_says_no_price() {
        for (said, shown) in [
            (
                "Opus 5.6 · For complex work and everyday tasks · $4/$20 per Mtok",
                "Opus 5.6 · For complex work and everyday tasks",
            ),
            (
                "Haiku 5.5 · Fastest for quick answers · $0.10/$0.50 per Mtok \
                 ($0.50/$2.50 for prompts over 100k)",
                "Haiku 5.5 · Fastest for quick answers",
            ),
            // In another form, nothing is cut.
            (
                "Sonnet 5.6 · Half the price of Opus per Mtok",
                "Sonnet 5.6 · Half the price of Opus per Mtok",
            ),
            ("Sonnet 5.6, $2/$10 per Mtok", "Sonnet 5.6, $2/$10 per Mtok"),
            (
                "Fable 5.2 · $8/$40 per Mtok until May",
                "Fable 5.2 · $8/$40 per Mtok until May",
            ),
        ] {
            let options = Options {
                models: vec![json!({"value": "one", "description": said})],
                ..Options::default()
            };
            assert_eq!(options.list()[1]["options"][0]["description"], shown);
        }
    }
}
