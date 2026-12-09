//! The `[features]` table of `node.toml`: which kinds of items a node uses
//! (SPEC.md §1.5, ADR-0035).
//!
//! Five features are switched by a boolean, each on by default: `epics`,
//! `stories`, `questions`, `reflexions` and `ressources`. Tasks are always
//! there. The `stories` feature may instead be a `[features.stories]` table,
//! whose `enabled` switches stories, whose `roles` switches the sub-feature
//! `stories.roles` (the roles and rights stories name, ADR-0038), and whose
//! `personas` switches `stories.personas`, a sub-feature of `stories.roles`;
//! both are off by default. Each key is inherited on its own: the nearest
//! node, itself or an ancestor, that declares it wins.

use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::item::Kind;
use crate::tree::NodePath;

/// One switch of `[features]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Feature {
    /// Epics, items of `epics/`.
    Epics,
    /// Stories, items of `stories/`.
    Stories,
    /// The roles stories are written for, with their rights, a sub-feature
    /// of stories.
    StoriesRoles,
    /// The personas stories are written for, a sub-feature of the roles.
    StoriesPersonas,
    /// Questions, items of `questions/`.
    Questions,
    /// Reflexions, items of `reflexions/`.
    Reflexions,
    /// Ressources, items of `ressources/`.
    Ressources,
}

impl Feature {
    /// Every feature, in the order the schema and the interface list them.
    pub const ALL: [Feature; 7] = [
        Feature::Epics,
        Feature::Stories,
        Feature::StoriesRoles,
        Feature::StoriesPersonas,
        Feature::Questions,
        Feature::Reflexions,
        Feature::Ressources,
    ];

    /// The key as the command line, JSON and the interface write it, such as
    /// `stories.personas`.
    pub fn id(self) -> &'static str {
        match self {
            Feature::Epics => "epics",
            Feature::Stories => "stories",
            Feature::StoriesRoles => "stories.roles",
            Feature::StoriesPersonas => "stories.personas",
            Feature::Questions => "questions",
            Feature::Reflexions => "reflexions",
            Feature::Ressources => "ressources",
        }
    }

    /// The feature whose key is `id`.
    pub fn from_id(id: &str) -> Option<Feature> {
        Feature::ALL
            .into_iter()
            .find(|feature| feature.id() == id.trim())
    }

    /// The value a node gets when no node above it declares the key: every
    /// feature is on, the roles and personas of stories are off.
    pub fn default_value(self) -> bool {
        !matches!(self, Feature::StoriesRoles | Feature::StoriesPersonas)
    }

    /// The feature a sub-feature belongs to: `stories` for `stories.roles`,
    /// `stories.roles` for `stories.personas`.
    pub fn parent(self) -> Option<Feature> {
        match self {
            Feature::StoriesRoles => Some(Feature::Stories),
            Feature::StoriesPersonas => Some(Feature::StoriesRoles),
            _ => None,
        }
    }

    /// The key of the feature in a `[features.stories]` table, for `stories`
    /// and its sub-features.
    pub fn stories_key(self) -> Option<&'static str> {
        match self {
            Feature::Stories => Some("enabled"),
            Feature::StoriesRoles => Some("roles"),
            Feature::StoriesPersonas => Some("personas"),
            _ => None,
        }
    }

    /// The feature that switches the items of `kind`; `None` for tasks, which
    /// are always there, and for archived items of unknown kind.
    pub fn of_kind(kind: Kind) -> Option<Feature> {
        match kind {
            Kind::Epic => Some(Feature::Epics),
            Kind::Story => Some(Feature::Stories),
            Kind::Question => Some(Feature::Questions),
            Kind::Reflexion => Some(Feature::Reflexions),
            Kind::Ressource => Some(Feature::Ressources),
            Kind::Task | Kind::Unknown => None,
        }
    }

    /// What the feature switches, for the schema.
    pub fn doc(self) -> &'static str {
        match self {
            Feature::Epics => "Epics: the items of `epics/` and their pages.",
            Feature::Stories => {
                "Stories: the items of `stories/` and their pages; written `stories = <bool>`, or `enabled` in a `[features.stories]` table."
            }
            Feature::StoriesRoles => {
                "The roles stories are written for, with their rights: `[roles]` and `[rights]` are read, and `roles` of a story checked, only where it is on, and stories are on too."
            }
            Feature::StoriesPersonas => {
                "The personas stories are written for, each holding a role: `[personas]` is read, and `personas` of a story checked, only where it is on, and `stories.roles` is on too."
            }
            Feature::Questions => "Questions: the items of `questions/` and their pages.",
            Feature::Reflexions => "Reflexions: the items of `reflexions/` and their pages.",
            Feature::Ressources => "Ressources: the items of `ressources/` and their pages.",
        }
    }
}

/// The `[features.stories]` table of one `node.toml`, or the boolean
/// `stories` stands for: `stories = false` is `enabled = false`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoriesDeclaration {
    /// Whether stories are on.
    pub enabled: Option<bool>,
    /// Whether the roles and rights of stories are on.
    pub roles: Option<bool>,
    /// Whether the personas of stories are on.
    pub personas: Option<bool>,
}

/// The `[features]` table of one `node.toml`, each key optional.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    /// Whether epics are on.
    pub epics: Option<bool>,
    /// Whether stories, and their roles and personas, are on.
    #[serde(default, deserialize_with = "stories")]
    pub stories: StoriesDeclaration,
    /// Whether questions are on.
    pub questions: Option<bool>,
    /// Whether reflexions are on.
    pub reflexions: Option<bool>,
    /// Whether ressources are on.
    pub ressources: Option<bool>,
}

/// Reads `stories` as a boolean or as a `[features.stories]` table.
fn stories<'de, D: Deserializer<'de>>(deserializer: D) -> Result<StoriesDeclaration, D::Error> {
    match toml::Value::deserialize(deserializer)? {
        toml::Value::Boolean(enabled) => Ok(StoriesDeclaration {
            enabled: Some(enabled),
            roles: None,
            personas: None,
        }),
        table @ toml::Value::Table(_) => table.try_into().map_err(D::Error::custom),
        other => Err(D::Error::custom(format!(
            "`stories = {other}` is neither a boolean nor a table"
        ))),
    }
}

impl Declaration {
    /// The value this file declares for `feature`, if any.
    pub fn get(&self, feature: Feature) -> Option<bool> {
        match feature {
            Feature::Epics => self.epics,
            Feature::Stories => self.stories.enabled,
            Feature::StoriesRoles => self.stories.roles,
            Feature::StoriesPersonas => self.stories.personas,
            Feature::Questions => self.questions,
            Feature::Reflexions => self.reflexions,
            Feature::Ressources => self.ressources,
        }
    }
}

/// What applies to a node: the value of each feature, inherited key by key,
/// and the node each comes from (`None` for the default).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Features {
    /// The value of each feature, in the order of [`Feature::ALL`].
    values: [bool; 7],
    /// The node each value comes from, in the same order.
    sources: [Option<NodePath>; 7],
}

impl Default for Features {
    fn default() -> Features {
        Features {
            values: Feature::ALL.map(Feature::default_value),
            sources: Default::default(),
        }
    }
}

/// The place of `feature` in [`Feature::ALL`].
fn index(feature: Feature) -> usize {
    Feature::ALL
        .iter()
        .position(|candidate| *candidate == feature)
        .unwrap_or_default()
}

impl Features {
    /// Applies the keys `declaration`, the file of `node`, gives over the
    /// inherited ones.
    pub fn apply(&mut self, declaration: &Declaration, node: &NodePath) {
        for feature in Feature::ALL {
            if let Some(value) = declaration.get(feature) {
                self.values[index(feature)] = value;
                self.sources[index(feature)] = Some(node.clone());
            }
        }
    }

    /// The value of `feature` as declared or defaulted, whatever its parent.
    pub fn value(&self, feature: Feature) -> bool {
        self.values[index(feature)]
    }

    /// The node `feature`'s value comes from; `None` for the default.
    pub fn source(&self, feature: Feature) -> Option<&NodePath> {
        self.sources[index(feature)].as_ref()
    }

    /// Whether `feature` is on: its value, and that of the feature it belongs
    /// to for a sub-feature.
    pub fn is_on(&self, feature: Feature) -> bool {
        self.value(feature) && feature.parent().is_none_or(|parent| self.is_on(parent))
    }

    /// The outermost feature, `feature` itself or one it belongs to, whose
    /// value is off: the one that decides that `feature` is off.
    pub fn deciding_off(&self, feature: Feature) -> Feature {
        let mut deciding = feature;
        let mut current = Some(feature);
        while let Some(candidate) = current {
            if !self.value(candidate) {
                deciding = candidate;
            }
            current = candidate.parent();
        }
        deciding
    }

    /// The values as JSON gives them, keyed by [`Feature::id`].
    pub fn values(&self) -> Values<'_> {
        Values(self)
    }

    /// The sources as JSON gives them, keyed by [`Feature::id`].
    pub fn sources(&self) -> Sources<'_> {
        Sources(self)
    }
}

/// The values of [`Features`], serialized as `{"epics": true, …}`.
#[derive(Debug, Clone, Copy)]
pub struct Values<'a>(&'a Features);

impl Serialize for Values<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(Feature::ALL.len()))?;
        for feature in Feature::ALL {
            map.serialize_entry(feature.id(), &self.0.value(feature))?;
        }
        map.end()
    }
}

/// The sources of [`Features`], serialized as `{"epics": "hermes", "stories": null, …}`.
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a>(&'a Features);

impl Serialize for Sources<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(Feature::ALL.len()))?;
        for feature in Feature::ALL {
            map.serialize_entry(feature.id(), &self.0.source(feature))?;
        }
        map.end()
    }
}

/// Where a value comes from, as the command line prints it: `own`, `from
/// <node>`, or `default`.
pub fn origin(node: &NodePath, source: Option<&NodePath>) -> String {
    match source {
        Some(source) if source == node => "own".to_owned(),
        Some(source) if source.is_home() => "from the home node".to_owned(),
        Some(source) => format!("from {source}"),
        None => "default".to_owned(),
    }
}

/// Unit tests of the `[features]` table.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::NodeFile;
    use crate::tree::Tree;
    use crate::tree::fixture::Repo;

    #[test]
    fn every_feature_is_on_by_default_but_the_roles_and_personas_of_stories() {
        let features = Features::default();
        for feature in Feature::ALL {
            assert_eq!(
                features.is_on(feature),
                !matches!(feature, Feature::StoriesRoles | Feature::StoriesPersonas),
                "{}",
                feature.id()
            );
            assert_eq!(features.source(feature), None);
        }
        assert_eq!(Feature::of_kind(Kind::Task), None);
    }

    #[test]
    fn stories_is_a_boolean_or_a_table_and_unknown_keys_are_refused() {
        let file: NodeFile =
            toml::from_str("[features]\nstories = false\nepics = false\n").unwrap();
        assert_eq!(file.features.get(Feature::Stories), Some(false));
        assert_eq!(file.features.get(Feature::Epics), Some(false));
        assert_eq!(file.features.get(Feature::StoriesPersonas), None);
        let file: NodeFile =
            toml::from_str("[features.stories]\npersonas = true\nroles = true\nenabled = true\n")
                .unwrap();
        assert_eq!(file.features.get(Feature::StoriesPersonas), Some(true));
        assert_eq!(file.features.get(Feature::StoriesRoles), Some(true));
        assert_eq!(file.features.get(Feature::Stories), Some(true));
        for text in [
            "[features]\ntasks = false\n",
            "[features]\nepics = \"no\"\n",
            "[features]\nstories = 1\n",
            "[features.stories]\npersona = true\n",
            "[features]\npersonas = true\n",
        ] {
            assert!(toml::from_str::<NodeFile>(text).is_err(), "{text}");
        }
    }

    #[test]
    fn each_key_is_inherited_on_its_own_and_the_nearest_declaration_wins() {
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "[features]\nreflexions = false\n\n[features.stories]\nroles = true\npersonas = true\n",
        )
        .write("hermes/lib/node.toml", "[features]\nreflexions = true\n")
        .write(
            "hermes/web/node.toml",
            "[features.stories]\nroles = false\n",
        )
        .write("hermes/web/tasks/t.md", "# t\n")
        .write("hermes/site/node.toml", "[features]\nstories = false\n")
        .write("hermes/lib/tasks/t.md", "# t\n")
        .write("hermes/site/tasks/t.md", "# t\n");
        let tree = Tree::load(repo.root()).unwrap();
        assert!(tree.configs.errors.is_empty(), "{:?}", tree.configs.errors);
        let lib = tree
            .configs
            .effective(&NodePath::new("hermes/lib"))
            .features;
        assert!(lib.is_on(Feature::Reflexions));
        assert_eq!(
            lib.source(Feature::Reflexions),
            Some(&NodePath::new("hermes/lib"))
        );
        assert!(lib.is_on(Feature::StoriesPersonas));
        assert_eq!(
            lib.source(Feature::StoriesPersonas),
            Some(&NodePath::new("hermes"))
        );
        let site = tree
            .configs
            .effective(&NodePath::new("hermes/site"))
            .features;
        assert!(!site.is_on(Feature::Reflexions));
        assert!(site.value(Feature::StoriesPersonas));
        assert!(!site.is_on(Feature::StoriesPersonas));
        assert!(!site.is_on(Feature::of_kind(Kind::Story).unwrap()));
        let web = tree
            .configs
            .effective(&NodePath::new("hermes/web"))
            .features;
        assert!(web.value(Feature::StoriesPersonas));
        assert!(!web.is_on(Feature::StoriesRoles));
        assert!(!web.is_on(Feature::StoriesPersonas));
    }

    #[test]
    fn the_features_serialize_as_maps_keyed_by_their_id() {
        let mut features = Features::default();
        let declaration: NodeFile = toml::from_str("[features]\nepics = false\n").unwrap();
        features.apply(&declaration.features, &NodePath::new("p"));
        assert_eq!(
            serde_json::to_value(features.values()).unwrap(),
            serde_json::json!({"epics": false, "stories": true, "stories.roles": false, "stories.personas": false, "questions": true, "reflexions": true, "ressources": true})
        );
        assert_eq!(
            serde_json::to_value(features.sources()).unwrap()["epics"],
            "p"
        );
        assert_eq!(
            serde_json::to_value(features.sources()).unwrap()["stories"],
            serde_json::Value::Null
        );
    }
}
