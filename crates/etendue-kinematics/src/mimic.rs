//! URDF `<mimic>`: a joint whose position follows another joint's,
//! `q_self = multiplier · q_master + offset`.
//!
//! A mimic joint is not a degree of freedom: it is not in the joint vector `q`
//! (nor in the manifest), and the Jacobian adds its motion to its master's
//! column, scaled by the multiplier. A chain of mimics (A mimics B mimics C) is
//! composed into one linear map of the root master. The root master is either
//! a commanded joint or a movable joint off the base → TCP path, which is held
//! at zero, so the mimic sits at its offset.

use crate::error::{Error, Result};

/// Where a joint's position comes from, given the joint vector `q`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum JointValue {
    /// A constant: fixed joints and off-path movable joints (zero), and mimics
    /// of off-path joints (their offset).
    Held(f64),
    /// Entry `i` of `q`.
    Active(usize),
    /// `multiplier · q[index] + offset`.
    Mimic {
        /// Index into `q` of the root master.
        index: usize,
        /// `d q_self / d q[index]`.
        multiplier: f64,
        /// `q_self` at `q[index] = 0`.
        offset: f64,
    },
}

impl JointValue {
    /// The joint position at `q`.
    pub(crate) fn at(self, q: &[f64]) -> f64 {
        match self {
            Self::Held(v) => v,
            Self::Active(i) => q[i],
            Self::Mimic {
                index,
                multiplier,
                offset,
            } => multiplier * q[index] + offset,
        }
    }

    /// The `q` index this joint moves with and `d q_self / d q[index]`.
    pub(crate) fn derivative(self) -> Option<(usize, f64)> {
        match self {
            Self::Held(_) => None,
            Self::Active(i) => Some((i, 1.0)),
            Self::Mimic {
                index, multiplier, ..
            } => Some((index, multiplier)),
        }
    }
}

/// One joint's `<mimic>`, by joint index.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MimicSpec {
    pub(crate) master: usize,
    pub(crate) multiplier: f64,
    pub(crate) offset: f64,
}

/// The value of every joint: `active[j]` is `Some(i)` for the commanded joints
/// (`q[i]`), `mimic[j]` is the joint's `<mimic>`, if any; every other joint is
/// held at zero.
///
/// # Errors
///
/// [`Error::InvalidModel`] if the mimics form a cycle.
pub(crate) fn resolve(
    names: &[String],
    active: &[Option<usize>],
    mimic: &[Option<MimicSpec>],
) -> Result<Vec<JointValue>> {
    (0..names.len())
        .map(|j| {
            let (mut multiplier, mut offset) = (1.0, 0.0);
            let mut at = j;
            let mut seen = vec![j];
            while let Some(m) = mimic[at] {
                // q_at = m.multiplier · q_master + m.offset, so
                // q_j = multiplier · (m.multiplier · q_master + m.offset) + offset.
                offset += multiplier * m.offset;
                multiplier *= m.multiplier;
                at = m.master;
                if seen.contains(&at) {
                    return Err(Error::InvalidModel(format!(
                        "joint `{}`: <mimic> joints form a cycle",
                        names[j]
                    )));
                }
                seen.push(at);
            }
            Ok(match (active[at], at == j) {
                (Some(i), true) => JointValue::Active(i),
                (Some(index), false) => JointValue::Mimic {
                    index,
                    multiplier,
                    offset,
                },
                (None, _) => JointValue::Held(offset),
            })
        })
        .collect()
}
