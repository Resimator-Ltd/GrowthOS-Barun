/// The three letters of a currency, such as EUR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Currency([u8; 3]);

impl Currency {
    pub const EUR: Self = Self(*b"EUR");

    /// Reads three capital letters. Anything else is not a currency.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        let code: [u8; 3] = code.as_bytes().try_into().ok()?;
        code.iter()
            .all(u8::is_ascii_uppercase)
            .then_some(Self(code))
    }
}

/// An amount in whole cents, never a floating-point number (R-25).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Money {
    pub cents: i64,
    pub currency: Currency,
}

impl Money {
    /// The two together. Nothing when the currencies differ or the sum does not fit.
    #[must_use]
    pub fn plus(self, other: Self) -> Option<Self> {
        if self.currency != other.currency {
            return None;
        }
        Some(Self {
            cents: self.cents.checked_add(other.cents)?,
            currency: self.currency,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    #[test]
    fn a_sum_stays_in_whole_cents() {
        assert_eq!(eur(10).plus(eur(20)), Some(eur(30)));
        assert_eq!(eur(10).plus(eur(-20)), Some(eur(-10)));
    }

    #[test]
    fn a_sum_that_makes_no_sense_is_nothing() {
        let usd = Money {
            cents: 1,
            currency: Currency::parse("USD").expect("a currency"),
        };
        assert_eq!(eur(1).plus(usd), None);
        assert_eq!(eur(i64::MAX).plus(eur(1)), None);
    }

    #[test]
    fn a_currency_is_three_capital_letters() {
        assert_eq!(Currency::parse("EUR"), Some(Currency::EUR));
        for wrong in ["", "eur", "EU", "EURO", "E1R", "€"] {
            assert_eq!(Currency::parse(wrong), None, "{wrong}");
        }
    }
}
