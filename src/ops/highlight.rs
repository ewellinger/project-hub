//! `hub feature highlight`: mark a feature as one of the user's own, so
//! `feature list` and the dashboard can tell it from the rest.

use crate::error::Result;
use crate::feature::Feature;
use crate::hub::Hub;

/// Touches only the feature file. Finished features are accepted: the mark
/// is a label, not an operation on the feature.
pub fn highlight(hub: &Hub, feature: &mut Feature, on: bool) -> Result<Vec<String>> {
    feature.highlighted = on;
    hub.save_feature(feature)?;
    let what = if on {
        "highlighted"
    } else {
        "no longer highlighted"
    };
    Ok(vec![format!("Feature '{}' {what}", feature.name)])
}
