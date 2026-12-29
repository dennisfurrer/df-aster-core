//! Arithmetic on decimals: a sum or a difference exact, a product exact to eighteen places, a
//! quotient kept to the places asked, and `None` where a figure would pass what a `Dec` holds.

use crate::utils::dec::round::{Round, divide};
use crate::utils::dec::{Dec, MAX_SCALE, ten};

impl Dec {
    #[must_use]
    pub fn checked_add(self, other: Dec) -> Option<Dec> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Dec { units: kept(a.checked_add(b)?)?, scale }.normal())
    }

    #[must_use]
    pub fn checked_sub(self, other: Dec) -> Option<Dec> {
        self.checked_add(other.negate())
    }

    /// Every figure added exactly, in order; zero for none. `None` once a
    /// running total passes what a `Dec` holds.
    #[must_use]
    pub fn checked_sum(figures: impl IntoIterator<Item = Dec>) -> Option<Dec> {
        figures.into_iter().try_fold(Dec::ZERO, Dec::checked_add)
    }

    /// Exact while the product fits eighteen places; past that, the nearest.
    #[must_use]
    pub fn checked_mul(self, other: Dec) -> Option<Dec> {
        let (a, b) = (self.normal(), other.normal());
        let scale = a.scale + b.scale;
        let Some(units) = a.units.checked_mul(b.units).and_then(kept) else {
            return wide_product(a.units, b.units, scale);
        };
        if scale <= MAX_SCALE {
            return Some(Dec { units, scale }.normal());
        }
        let units = divide(units, ten(scale - MAX_SCALE)?, Round::Nearest);
        Some(Dec { units, scale: MAX_SCALE }.normal())
    }

    /// `self / other` kept to `places` behind the point.
    #[must_use]
    pub fn checked_div(self, other: Dec, places: u32, round: Round) -> Option<Dec> {
        if other.units == 0 || places > MAX_SCALE {
            return None;
        }
        let (a, b) = (self.normal(), other.normal());
        // At one scale a/b is a division of integers. Its digits behind the
        // point come one at a time from the remainder, which stays below the
        // divisor, so nothing grows past the quotient itself (scaling the
        // numerator up front would overflow for figures in the hundreds of
        // millions at ten places).
        let scale = a.scale.max(b.scale);
        let top = a.units.checked_mul(ten(scale - a.scale)?)?;
        let bottom = b.units.checked_mul(ten(scale - b.scale)?)?;
        let negative = (top < 0) != (bottom < 0);
        let (top, bottom) = (top.unsigned_abs(), bottom.unsigned_abs());
        let mut units = top / bottom;
        let mut rest = top % bottom;
        let mut scale = 0;
        // An exact quotient stops where it ends: the zeros after it would only use up the i128.
        while scale < places && rest != 0 {
            rest = rest.checked_mul(10)?;
            units = units.checked_mul(10)?.checked_add(rest / bottom)?;
            rest %= bottom;
            scale += 1;
        }
        let away = match round {
            Round::Down => false,
            Round::Up => rest != 0,
            Round::Nearest => rest != 0 && rest >= bottom - rest,
        };
        let units = i128::try_from(units.checked_add(u128::from(away))?).ok()?;
        let units = if negative { -units } else { units };
        Some(Dec { units, scale }.normal())
    }
}

/// `units`, or `None` for `i128::MIN`: a `Dec` never holds it, so its sign can always be flipped.
fn kept(units: i128) -> Option<i128> {
    (units != i128::MIN).then_some(units)
}

/// `a * b / 10^scale` for units whose product passes an `i128`: kept in 256 bits until it is cut to
/// eighteen places, to the nearest. `None` when what is left still passes what a `Dec` holds.
fn wide_product(a: i128, b: i128, scale: u32) -> Option<Dec> {
    let mut limbs = [0u64; 4];
    let (x, y) = (a.unsigned_abs(), b.unsigned_abs());
    for (at, left) in [x as u64, (x >> 64) as u64].into_iter().enumerate() {
        let mut carry = 0u128;
        for (over, right) in [y as u64, (y >> 64) as u64].into_iter().enumerate() {
            let sum = u128::from(left) * u128::from(right) + u128::from(limbs[at + over]) + carry;
            limbs[at + over] = sum as u64;
            carry = sum >> 64;
        }
        limbs[at + 2] = carry as u64;
    }
    let mut scale = scale;
    if scale > MAX_SCALE {
        let by = 10u64.checked_pow(scale - MAX_SCALE)?;
        let rest = cut(&mut limbs, by);
        if rest >= by - rest {
            for limb in &mut limbs {
                let (next, carried) = limb.overflowing_add(1);
                *limb = next;
                if !carried {
                    break;
                }
            }
        }
        scale = MAX_SCALE;
    }
    while scale > 0 {
        let mut shorter = limbs;
        if cut(&mut shorter, 10) != 0 {
            break;
        }
        limbs = shorter;
        scale -= 1;
    }
    let [low, high, 0, 0] = limbs else {
        return None;
    };
    let units = i128::try_from((u128::from(high) << 64) | u128::from(low)).ok()?;
    Some(Dec { units: if (a < 0) == (b < 0) { units } else { -units }, scale })
}

/// Divides 256 bits, the low limb first, by `by` and gives the remainder.
fn cut(limbs: &mut [u64; 4], by: u64) -> u64 {
    let mut rest = 0u128;
    for limb in limbs.iter_mut().rev() {
        let value = (rest << 64) | u128::from(*limb);
        // The remainder is under `by`, so the quotient is under 2^64.
        *limb = (value / u128::from(by)) as u64;
        rest = value % u128::from(by);
    }
    rest as u64
}

#[cfg(test)]
#[path = "tests/arith.rs"]
mod tests;
