use aether_contracts::PhysicalUnit;
use serde::{Deserialize, Serialize};

/// SI-derived dimensional exponents (Length in mm, Angle in rad, Force in N).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Dimension {
    pub length: i8,
    pub angle: i8,
    pub force: i8,
}

impl Dimension {
    pub const SCALAR: Self = Self {
        length: 0,
        angle: 0,
        force: 0,
    };
    pub const LENGTH: Self = Self {
        length: 1,
        angle: 0,
        force: 0,
    };
    pub const AREA: Self = Self {
        length: 2,
        angle: 0,
        force: 0,
    };
    pub const VOLUME: Self = Self {
        length: 3,
        angle: 0,
        force: 0,
    };
    pub const ANGLE: Self = Self {
        length: 0,
        angle: 1,
        force: 0,
    };
    pub const FORCE: Self = Self {
        length: 0,
        angle: 0,
        force: 1,
    };
    pub const STRESS: Self = Self {
        length: -2,
        angle: 0,
        force: 1,
    };
}

/// Dimensional scalar quantity normalized to canonical base units (mm, rad, N).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub dim: Dimension,
}

impl Quantity {
    pub fn new(value: f64, dim: Dimension) -> Self {
        Self { value, dim }
    }

    pub fn from_contract_unit(val: f64, unit: PhysicalUnit) -> Self {
        match unit {
            PhysicalUnit::Millimeter => Self::new(val, Dimension::LENGTH),
            PhysicalUnit::Centimeter => Self::new(val * 10.0, Dimension::LENGTH),
            PhysicalUnit::Meter => Self::new(val * 1000.0, Dimension::LENGTH),
            PhysicalUnit::Inch => Self::new(val * 25.4, Dimension::LENGTH),
            PhysicalUnit::Degree => Self::new(val.to_radians(), Dimension::ANGLE),
            PhysicalUnit::Radian => Self::new(val, Dimension::ANGLE),
            PhysicalUnit::Newton => Self::new(val, Dimension::FORCE),
            PhysicalUnit::MegaPascal => Self::new(val, Dimension::STRESS),
            PhysicalUnit::Dimensionless => Self::new(val, Dimension::SCALAR),
        }
    }

    pub fn to_contract_unit(&self, unit: PhysicalUnit) -> Result<f64, String> {
        let target_dim = Self::from_contract_unit(1.0, unit).dim;
        if self.dim != target_dim {
            return Err(format!(
                "Unit conversion dimension mismatch: {:?} cannot convert to {:?} ({:?})",
                self.dim, unit, target_dim
            ));
        }
        let factor = match unit {
            PhysicalUnit::Millimeter => 1.0,
            PhysicalUnit::Centimeter => 10.0,
            PhysicalUnit::Meter => 1000.0,
            PhysicalUnit::Inch => 25.4,
            PhysicalUnit::Degree => std::f64::consts::PI / 180.0,
            PhysicalUnit::Radian => 1.0,
            PhysicalUnit::Newton => 1.0,
            PhysicalUnit::MegaPascal => 1.0,
            PhysicalUnit::Dimensionless => 1.0,
        };
        Ok(self.value / factor)
    }

    pub fn try_add(self, rhs: Self) -> Result<Self, String> {
        if self.dim != rhs.dim {
            return Err(format!(
                "Dimension mismatch in addition: {:?} + {:?}",
                self.dim, rhs.dim
            ));
        }
        Ok(Self::new(self.value + rhs.value, self.dim))
    }

    pub fn try_sub(self, rhs: Self) -> Result<Self, String> {
        if self.dim != rhs.dim {
            return Err(format!(
                "Dimension mismatch in subtraction: {:?} - {:?}",
                self.dim, rhs.dim
            ));
        }
        Ok(Self::new(self.value - rhs.value, self.dim))
    }

    pub fn mul_qty(self, rhs: Self) -> Self {
        Self::new(
            self.value * rhs.value,
            Dimension {
                length: self.dim.length + rhs.dim.length,
                angle: self.dim.angle + rhs.dim.angle,
                force: self.dim.force + rhs.dim.force,
            },
        )
    }

    pub fn div_qty(self, rhs: Self) -> Result<Self, String> {
        if rhs.value.abs() < 1e-15 {
            return Err("Division by zero in Quantity::div_qty".into());
        }
        Ok(Self::new(
            self.value / rhs.value,
            Dimension {
                length: self.dim.length - rhs.dim.length,
                angle: self.dim.angle - rhs.dim.angle,
                force: self.dim.force - rhs.dim.force,
            },
        ))
    }

    pub fn sqrt_qty(self) -> Result<Self, String> {
        if self.value < 0.0 {
            return Err(format!(
                "Cannot take square root of negative quantity {}",
                self.value
            ));
        }
        if self.dim.length % 2 != 0 || self.dim.angle % 2 != 0 || self.dim.force % 2 != 0 {
            return Err(format!(
                "Dimension exponents {:?} are not divisible by 2 in sqrt_qty",
                self.dim
            ));
        }
        Ok(Self::new(
            self.value.sqrt(),
            Dimension {
                length: self.dim.length / 2,
                angle: self.dim.angle / 2,
                force: self.dim.force / 2,
            },
        ))
    }

    pub fn sin_angle(self) -> Result<Self, String> {
        if self.dim != Dimension::ANGLE && self.dim != Dimension::SCALAR {
            return Err(format!("sin_angle requires angle/scalar, got {:?}", self.dim));
        }
        Ok(Self::new(self.value.sin(), Dimension::SCALAR))
    }

    pub fn cos_angle(self) -> Result<Self, String> {
        if self.dim != Dimension::ANGLE && self.dim != Dimension::SCALAR {
            return Err(format!("cos_angle requires angle/scalar, got {:?}", self.dim));
        }
        Ok(Self::new(self.value.cos(), Dimension::SCALAR))
    }

    pub fn tan_angle(self) -> Result<Self, String> {
        if self.dim != Dimension::ANGLE && self.dim != Dimension::SCALAR {
            return Err(format!("tan_angle requires angle/scalar, got {:?}", self.dim));
        }
        Ok(Self::new(self.value.tan(), Dimension::SCALAR))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unit_dimensional_algebra() {
        let q1 = Quantity::from_contract_unit(120.0, PhysicalUnit::Millimeter);
        let q2 = Quantity::from_contract_unit(3.5, PhysicalUnit::Centimeter);
        let sum = q1.try_add(q2).expect("same length dim should add");
        assert!((sum.value - 155.0).abs() < 1e-12);

        let angle = Quantity::from_contract_unit(45.0, PhysicalUnit::Degree);
        let bad = Quantity::from_contract_unit(10.0, PhysicalUnit::Millimeter).try_add(angle);
        assert!(bad.is_err(), "adding mm and deg must fail");

        let area = Quantity::from_contract_unit(10.0, PhysicalUnit::Millimeter)
            .mul_qty(Quantity::from_contract_unit(10.0, PhysicalUnit::Millimeter));
        let side = area.sqrt_qty().expect("area sqrt gives length");
        assert_eq!(side.dim, Dimension::LENGTH);
        assert!((side.value - 10.0).abs() < 1e-12);

        let bad_sqrt = Quantity::from_contract_unit(10.0, PhysicalUnit::Millimeter).sqrt_qty();
        assert!(bad_sqrt.is_err());

        let sin45 = angle.sin_angle().expect("sin of angle");
        assert!((sin45.value - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    }
}
