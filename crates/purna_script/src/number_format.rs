// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! C `%g` number formatting, which is what Roblox uses when it prints Vector3, CFrame,
//! Color3 and friends: six significant digits, no f32 noise, no trailing zeros.

/// `printf("%.{precision}g", value)`.
pub fn format_g(value: f64, precision: usize) -> String {
    if value.is_nan() {
        return if value.is_sign_negative() {
            "-nan"
        } else {
            "nan"
        }
        .into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let p = precision.max(1);
    let sci = format!("{:.*e}", p - 1, value);
    let (mantissa, exp) = sci.split_once('e').expect("exponent form");
    let exp: i32 = exp.parse().expect("integer exponent");
    if exp < -4 || exp >= p as i32 {
        let mantissa = trim_zeros(mantissa);
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", exp.abs());
    }
    let decimals = (p as i32 - 1 - exp).max(0) as usize;
    trim_zeros(&format!("{value:.decimals$}")).to_owned()
}

fn trim_zeros(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

/// An `f32` component as Roblox prints it (`%g`, six digits).
pub fn component(v: f32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    format_g(v as f64, 6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_c_printf_g() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (1.0, "1"),
            (0.1, "0.1"),
            (-2.5, "-2.5"),
            (100000.0, "100000"),
            (1234567.0, "1.23457e+06"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1.0 / 3.0, "0.333333"),
            (std::f64::consts::FRAC_1_SQRT_2, "0.707107"),
            (123456.7, "123457"),
            (1e21, "1e+21"),
        ];
        for (v, want) in cases {
            assert_eq!(format_g(*v, 6), *want, "{v}");
        }
    }

    #[test]
    fn f32_noise_is_hidden() {
        assert_eq!(component(0.1_f32 + 0.2_f32), "0.3");
        assert_eq!(component(0.3_f32 * 3.0), "0.9");
        assert_eq!(component(5.0e-8), "5e-08");
    }
}
