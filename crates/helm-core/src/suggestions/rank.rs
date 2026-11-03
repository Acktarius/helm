//! Decayed visit counts, rank order, and the 500-record cap.
//!
//! `score = v · 2^(−age/H)` with `age = max(0, today − last)`. A visit stores
//! `v ← round(min(saturation, score + 1))` at a step of [`VISIT_ROUNDING`].
//! By induction that `v` is the exponential sum of the visit days, up to rounding.

use std::cmp::Ordering;

use helm_api::FavoritePathSegment;

use super::{
    SuggestionPath, UtcDaySource, HALF_LIFE_DAYS, RECORD_CAP, SCORE_FLOOR, VISIT_ROUNDING,
    VISIT_SATURATION,
};

/// One learned folder, scored against a UTC day number.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitRecord {
    pub path: SuggestionPath,
    pub visits: f64,
    pub last_visit: i64,
}

/// The stored visit value after one update, already rounded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpdatedVisit {
    pub visits: f64,
    pub last_visit: i64,
}

/// What [`admit_visit`] did with the candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmitOutcome {
    Inserted,
    Updated,
    Evicted {
        removed: SuggestionPath,
    },
    /// The store is full and this candidate ranks last, so it is not stored.
    Rejected,
}

/// `v · 2^(−max(0, today−last)/H)`. `None` when `visits` is not a finite
/// non-negative number or the half-life cannot produce a finite score.
pub fn score(visits: f64, last_visit: i64, today: i64) -> Option<f64> {
    if !visits.is_finite() || visits < 0.0 || HALF_LIFE_DAYS == 0 {
        return None;
    }
    let age = if today > last_visit {
        today.saturating_sub(last_visit)
    } else {
        0
    };
    let exponent = -(age as f64) / f64::from(HALF_LIFE_DAYS);
    let factor = exponent.exp2();
    let scored = visits * factor;
    scored.is_finite().then_some(scored)
}

/// Nearest multiple of [`VISIT_ROUNDING`]. Half steps round away from zero,
/// matching [`f64::round`].
pub fn round_visits(value: f64) -> Option<f64> {
    let steps = visit_steps(value)?;
    let rounded = (steps as f64) * VISIT_ROUNDING;
    rounded.is_finite().then_some(rounded)
}

pub(crate) fn format_visits(value: f64) -> Option<String> {
    let steps = visit_steps(value)?;
    let scale = rounding_scale()?;
    if steps <= 0 {
        return None;
    }
    let whole = steps.div_euclid(scale);
    let frac = steps.rem_euclid(scale) as u64;
    let width = usize::try_from(scale.ilog10()).unwrap_or(0);
    Some(format!("{whole}.{frac:0width$}"))
}

fn rounding_scale() -> Option<i64> {
    let scale = (1.0 / VISIT_ROUNDING).round();
    if scale.is_finite() && scale >= 1.0 && scale <= i64::MAX as f64 {
        Some(scale as i64)
    } else {
        None
    }
}

fn visit_steps(value: f64) -> Option<i64> {
    if !(value.is_finite() && VISIT_ROUNDING.is_finite() && VISIT_ROUNDING > 0.0) {
        return None;
    }
    let steps = (value / VISIT_ROUNDING).round();
    if !(steps.is_finite() && steps >= i64::MIN as f64 && steps <= i64::MAX as f64) {
        return None;
    }
    Some(steps as i64)
}

/// Apply one visit on `today` and store the rounded result.
pub fn record_visit(visits: f64, last_visit: i64, today: i64) -> Option<UpdatedVisit> {
    let summed = score(visits, last_visit, today)? + 1.0;
    if !summed.is_finite() {
        return None;
    }
    let cap = f64::from(VISIT_SATURATION);
    let capped = if summed > cap { cap } else { summed };
    let rounded = round_visits(capped)?;
    let rounded = if rounded > cap { cap } else { rounded };
    (rounded.is_finite() && rounded > 0.0).then_some(UpdatedVisit {
        visits: rounded,
        last_visit: today,
    })
}

/// Best rank first: higher score, newer `last_visit`, larger `v`, then
/// ascending lossless path bytes. Equal only when every key matches.
pub fn cmp_rank(left: &VisitRecord, right: &VisitRecord, today: i64) -> Ordering {
    match cmp_finite_desc(
        score(left.visits, left.last_visit, today),
        score(right.visits, right.last_visit, today),
    ) {
        Ordering::Equal => {}
        order => return order,
    }
    match right.last_visit.cmp(&left.last_visit) {
        Ordering::Equal => {}
        order => return order,
    }
    match cmp_finite_desc(Some(left.visits), Some(right.visits)) {
        Ordering::Equal => {}
        order => return order,
    }
    path_order_key(&left.path).cmp(&path_order_key(&right.path))
}

/// Drop records whose score is below [`SCORE_FLOOR`]. A non-finite score goes too.
pub fn prune_expired(records: &mut Vec<VisitRecord>, today: i64) {
    records.retain(|record| {
        matches!(
            score(record.visits, record.last_visit, today),
            Some(value) if value >= SCORE_FLOOR
        )
    });
}

/// Record one visit. A new folder starts at `v = 1`. A full store evicts the
/// lowest-ranked record, unless the candidate itself ranks last.
pub fn admit_visit(
    records: &mut Vec<VisitRecord>,
    path: SuggestionPath,
    today: &dyn UtcDaySource,
) -> Option<AdmitOutcome> {
    let today = today.utc_day();
    if let Some(index) = records.iter().position(|record| record.path == path) {
        let updated = record_visit(records[index].visits, records[index].last_visit, today)?;
        records[index].visits = updated.visits;
        records[index].last_visit = updated.last_visit;
        prune_expired(records, today);
        return Some(AdmitOutcome::Updated);
    }
    prune_expired(records, today);
    let candidate = VisitRecord {
        path,
        visits: 1.0,
        last_visit: today,
    };
    if records.len() >= RECORD_CAP && ranks_strictly_last(&candidate, records, today) {
        return Some(AdmitOutcome::Rejected);
    }
    if records.len() >= RECORD_CAP {
        let removed = records.swap_remove(worst_index(records, today)).path;
        records.push(candidate);
        return Some(AdmitOutcome::Evicted { removed });
    }
    records.push(candidate);
    Some(AdmitOutcome::Inserted)
}

fn ranks_strictly_last(candidate: &VisitRecord, records: &[VisitRecord], today: i64) -> bool {
    !records.is_empty()
        && records
            .iter()
            .all(|record| cmp_rank(candidate, record, today) == Ordering::Greater)
}

fn worst_index(records: &[VisitRecord], today: i64) -> usize {
    let mut worst = 0;
    for index in 1..records.len() {
        if cmp_rank(&records[index], &records[worst], today) == Ordering::Greater {
            worst = index;
        }
    }
    worst
}

/// Higher finite value ranks first. A missing or non-finite value ranks last.
fn cmp_finite_desc(left: Option<f64>, right: Option<f64>) -> Ordering {
    match (finite(left), finite(right)) {
        (Some(left), Some(right)) => match left.partial_cmp(&right) {
            Some(Ordering::Greater) => Ordering::Less,
            Some(Ordering::Less) => Ordering::Greater,
            _ => Ordering::Equal,
        },
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite())
}

/// Length-prefixed path identity. Text and native segments stay distinct, and
/// the byte order is the final rank key.
fn path_order_key(path: &SuggestionPath) -> Vec<u8> {
    let SuggestionPath::Local { segments } = path;
    let mut key = Vec::new();
    key.extend_from_slice(&(segments.len() as u64).to_be_bytes());
    for segment in segments {
        match segment {
            FavoritePathSegment::Text { value } => push_text(&mut key, 1, &[value]),
            FavoritePathSegment::Native { encoding, hex } => {
                push_text(&mut key, 2, &[encoding, hex]);
            }
        }
    }
    key
}

fn push_text(key: &mut Vec<u8>, tag: u8, fields: &[&str]) {
    key.push(tag);
    for field in fields {
        let bytes = field.as_bytes();
        key.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
        key.extend_from_slice(bytes);
    }
}
