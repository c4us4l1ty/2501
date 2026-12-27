//! Dimensioned quantities for the mind language.
//!
//! A value is stored as its SI magnitude plus integer exponents over
//! (mass, length, time). Arithmetic checks dimensions, so a dimensionally
//! inconsistent belief or definition cannot be formed in the first place.

pub const BASE_UNITS: [&str; 3] = ["kg", "m", "s"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dims(pub [i32; 3]);

impl Dims {
    pub const NONE: Dims = Dims([0, 0, 0]);

    /// The dimensions of a product, or None if a component would overflow. An
    /// overflow is refused rather than wrapped, since a wrapped exponent can
    /// match the wrong dimensions.
    pub fn times(self, other: Dims) -> Option<Dims> {
        let mut out = [0; 3];
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = self.0[index].checked_add(other.0[index])?;
        }
        Some(Dims(out))
    }

    pub fn scaled(self, power: i32) -> Option<Dims> {
        let mut out = [0; 3];
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = self.0[index].checked_mul(power)?;
        }
        Some(Dims(out))
    }

    pub fn over(self, other: Dims) -> Option<Dims> {
        self.times(other.scaled(-1)?)
    }
}

/// The refusal for arithmetic on exponents too large to represent.
pub fn too_large() -> String {
    "the units are too large to combine".to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    pub si: f64,
    pub dims: Dims,
}

impl Quantity {
    pub fn new(si: f64, dims: Dims) -> Quantity {
        Quantity { si, dims }
    }

    pub fn times(self, other: Quantity) -> Result<Quantity, String> {
        let dims = self.dims.times(other.dims).ok_or_else(too_large)?;
        Ok(Quantity::new(self.si * other.si, dims))
    }

    pub fn over(self, other: Quantity) -> Result<Quantity, String> {
        let dims = self.dims.over(other.dims).ok_or_else(too_large)?;
        Ok(Quantity::new(self.si / other.si, dims))
    }

    pub fn powi(self, exponent: i32) -> Result<Quantity, String> {
        let dims = self.dims.scaled(exponent).ok_or_else(too_large)?;
        Ok(Quantity::new(self.si.powi(exponent), dims))
    }

    pub fn plus(self, other: Quantity) -> Result<Quantity, String> {
        self.require_same_dims(other)?;
        Ok(Quantity::new(self.si + other.si, self.dims))
    }

    pub fn minus(self, other: Quantity) -> Result<Quantity, String> {
        self.require_same_dims(other)?;
        Ok(Quantity::new(self.si - other.si, self.dims))
    }

    fn require_same_dims(self, other: Quantity) -> Result<(), String> {
        if self.dims == other.dims {
            Ok(())
        } else {
            Err(format!(
                "dimension mismatch: {} cannot be combined with {}",
                dims_text(self.dims),
                dims_text(other.dims)
            ))
        }
    }
}

/// Unit name to (scale to SI, dimensions). Deliberately small: every entry is
/// a unit a physics demonstration needs, and adding one is a reviewed change.
pub fn unit_entry(name: &str) -> Option<(f64, Dims)> {
    match name {
        "kg" => Some((1.0, Dims([1, 0, 0]))),
        "g" => Some((0.001, Dims([1, 0, 0]))),
        "m" => Some((1.0, Dims([0, 1, 0]))),
        "km" => Some((1000.0, Dims([0, 1, 0]))),
        "s" => Some((1.0, Dims([0, 0, 1]))),
        "min" => Some((60.0, Dims([0, 0, 1]))),
        "N" => Some((1.0, Dims([1, 1, -2]))),
        "J" => Some((1.0, Dims([1, 2, -2]))),
        "W" => Some((1.0, Dims([1, 2, -3]))),
        _ => None,
    }
}

pub fn is_unit_name(name: &str) -> bool {
    unit_entry(name).is_some()
}

/// A parsed unit expression such as `m/s^2`: its SI scale, its dimensions,
/// and the text as written (kept for display and provenance).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitExpr {
    pub scale: f64,
    pub dims: Dims,
    pub text: String,
}

/// Parses `name`, `name^n`, joined by `*` and `/`, read left to right.
pub fn parse_unit_expr(text: &str) -> Result<UnitExpr, String> {
    let trimmed = text.trim();
    let mut scale = 1.0;
    let mut dims = Dims::NONE;
    let mut sign = 1;
    let mut term = String::new();
    for character in trimmed.chars() {
        if character == '*' || character == '/' {
            apply_term(&term, sign, &mut scale, &mut dims)?;
            term.clear();
            sign = if character == '/' { -1 } else { 1 };
        } else {
            term.push(character);
        }
    }
    apply_term(&term, sign, &mut scale, &mut dims)?;
    Ok(UnitExpr {
        scale,
        dims,
        text: trimmed.to_owned(),
    })
}

fn apply_term(term: &str, sign: i32, scale: &mut f64, dims: &mut Dims) -> Result<(), String> {
    let (name, exponent) = match term.split_once('^') {
        Some((name, power)) => {
            let exponent = power
                .parse::<i32>()
                .map_err(|_| format!("invalid exponent in unit '{term}'"))?;
            (name, exponent)
        }
        None => (term, 1),
    };
    let (unit_scale, unit_dims) =
        unit_entry(name).ok_or_else(|| format!("unknown unit '{name}'"))?;
    let power = sign.checked_mul(exponent).ok_or_else(too_large)?;
    *scale *= unit_scale.powi(power);
    let factor = unit_dims.scaled(power).ok_or_else(too_large)?;
    *dims = dims.times(factor).ok_or_else(too_large)?;
    Ok(())
}

/// Human-readable dimensions, e.g. `m/s^2` or `kg*m/s^2`.
pub fn dims_text(dims: Dims) -> String {
    if dims == Dims::NONE {
        return "dimensionless".to_owned();
    }
    let mut numerator = Vec::new();
    let mut denominator = Vec::new();
    for (index, &exponent) in dims.0.iter().enumerate() {
        match exponent.signum() {
            1 => numerator.push(power_text(BASE_UNITS[index], exponent)),
            -1 => denominator.push(power_text(BASE_UNITS[index], -exponent)),
            _ => {}
        }
    }
    let top = if numerator.is_empty() {
        "1".to_owned()
    } else {
        numerator.join("*")
    };
    if denominator.is_empty() {
        top
    } else {
        format!("{top}/{}", denominator.join("*"))
    }
}

fn power_text(name: &str, exponent: i32) -> String {
    if exponent == 1 {
        name.to_owned()
    } else {
        format!("{name}^{exponent}")
    }
}

pub fn parse_magnitude(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("'{text}' is not a number"))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(format!("'{text}' is not a finite number"))
    }
}

/// Compact decimal output: integers stay bare, extremes use exponent form.
pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let magnitude = value.abs();
    if !(1e-4..1e6).contains(&magnitude) {
        return format!("{value:.6e}");
    }
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_units_carry_exponents() {
        let unit = parse_unit_expr("m/s^2").expect("m/s^2 parses");
        assert_eq!(unit.dims, Dims([0, 1, -2]));
        assert!((unit.scale - 1.0).abs() < 1e-12);
    }

    #[test]
    fn newton_is_kilogram_metre_per_second_squared() {
        let unit = parse_unit_expr("N").expect("N parses");
        assert_eq!(unit.dims, Dims([1, 1, -2]));
    }

    #[test]
    fn prefixed_units_scale_to_si() {
        let unit = parse_unit_expr("km").expect("km parses");
        assert!((unit.scale - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn unknown_units_are_refused() {
        assert!(parse_unit_expr("furlong").is_err());
        assert!(parse_unit_expr("").is_err());
        assert!(parse_unit_expr("m/").is_err());
    }

    #[test]
    fn addition_requires_matching_dimensions() {
        let mass = Quantity::new(1.0, Dims([1, 0, 0]));
        let length = Quantity::new(1.0, Dims([0, 1, 0]));
        assert!(mass.plus(length).is_err());
        assert!(mass.minus(mass).is_ok());
    }

    #[test]
    fn numbers_format_compactly() {
        assert_eq!(format_number(5.0), "5");
        assert_eq!(format_number(10.0), "10");
        assert_eq!(format_number(0.25), "0.25");
        assert_eq!(format_number(1.0e7), "1.000000e7");
    }

    #[test]
    fn dimensions_render_as_text() {
        assert_eq!(dims_text(Dims([0, 1, -2])), "m/s^2");
        assert_eq!(dims_text(Dims([1, 1, -2])), "kg*m/s^2");
        assert_eq!(dims_text(Dims::NONE), "dimensionless");
    }

    #[test]
    fn exponents_that_overflow_are_refused_rather_than_wrapped() {
        // `-1 * -2147483648` overflows, which panicked in a debug build and
        // wrapped in a release build.
        assert!(parse_unit_expr("kg/m^-2147483648").is_err());
        // `kg^2147483647 * kg` overflows the sum of the kilogram exponents.
        assert!(parse_unit_expr("kg^2147483647*kg").is_err());
        assert!(parse_unit_expr("m^-2147483648").is_ok());
    }
}
