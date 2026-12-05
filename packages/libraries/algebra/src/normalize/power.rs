use std::mem;

use evaluator::Error;
use node::{Division, Node, NodeType, Number, Power};

use crate::normalize::{NormalizeNode, create_number, get_number_value};

impl NormalizeNode for Power {
    fn normalize_node(&mut self) -> Result<Option<Node>, Error> {
        let exponent = get_number_value(self.exponent.as_ref());

        // normalizes x^1 to x
        if exponent == Some(1.0) {
            return Ok(Some(mem::replace(
                self.base.as_mut(),
                Number::new_node(0.0),
            )));
        }

        // checks whether the base is strictly positive
        let positive_base = get_number_value(self.base.as_ref())
            .is_some_and(|value| value > 0.0);

        // checks whether the exponent is a negative integer
        let negative_integer =
            exponent.is_some_and(|value| value < 0.0 && value.fract() == 0.0);

        // preserves powers whose reciprocal transformation
        // cannot be justified
        if !positive_base && !negative_integer {
            return Ok(None);
        }

        // extracts an explicit negative sign from the exponent
        let exponent = match self.exponent.as_mut() {
            Node::Negate(negate) => {
                mem::replace(negate.value.as_mut(), Number::new_node(0.0))
            }

            Node::Product(product) => {
                let Some(value) =
                    product.elements.first().and_then(get_number_value)
                else {
                    return Ok(None);
                };

                if value >= 0.0 {
                    return Ok(None);
                }

                // removes the negative sign from the coefficient
                if value == -1.0 {
                    product.elements.remove(0);
                } else {
                    product.elements[0] = create_number(-value);
                }

                // collapses redundant single-factor products
                match product.elements.len() {
                    1 => product.elements.remove(0),
                    _ => mem::replace(
                        self.exponent.as_mut(),
                        Number::new_node(0.0),
                    ),
                }
            }

            _ => return Ok(None),
        };

        let base = mem::replace(self.base.as_mut(), Number::new_node(0.0));

        // constructs an already normalized denominator
        let divisor = if get_number_value(&exponent) == Some(1.0) {
            base
        } else {
            Power::new(base, exponent)
        };

        // evaluates a numerical reciprocal directly
        if let Some(value) = get_number_value(&divisor) {
            if value == 0.0 {
                return Err(Error::invalid_node(NodeType::Division));
            }

            let reciprocal = 1.0 / value;

            if !reciprocal.is_finite() {
                return Err(Error::invalid_node(NodeType::Division));
            }

            return Ok(Some(create_number(reciprocal)));
        }

        // normalizes x^(-a) to 1/x^a
        Ok(Some(Division::new(Number::new_node(1.0), divisor)))
    }
}

#[cfg(test)]
mod test {
    use node::{Division, Negate, Number, Power, Product, Sum, Symbol};

    use crate::Normalize;

    #[test]
    fn power_remove_identity() {
        let mut output = Power::new(Symbol::new("x"), Number::new_node(1.0));
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_negative_one() {
        let mut output =
            Power::new(Symbol::new("x"), Negate::new(Number::new_node(1.0)));
        let expected = Division::new(Number::new_node(1.0), Symbol::new("x"));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_negative_integer() {
        let mut output =
            Power::new(Symbol::new("x"), Negate::new(Number::new_node(2.0)));
        let expected = Division::new(
            Number::new_node(1.0),
            Power::new(Symbol::new("x"), Number::new_node(2.0)),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_negative_symbolic_exponent() {
        let mut output =
            Power::new(Number::new_node(2.0), Negate::new(Symbol::new("x")));
        let expected = Division::new(
            Number::new_node(1.0),
            Power::new(Number::new_node(2.0), Symbol::new("x")),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_negative_fractional_exponent() {
        let mut output = Power::new(
            Number::new_node(2.0),
            Negate::new(Number::new_node(0.5)),
        );
        let expected = Division::new(
            Number::new_node(1.0),
            Power::new(Number::new_node(2.0), Number::new_node(0.5)),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_preserve_unknown_base_negative_fractional() {
        let mut output =
            Power::new(Symbol::new("x"), Negate::new(Number::new_node(0.5)));
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_preserve_unknown_base_negative_symbolic() {
        let mut output =
            Power::new(Symbol::new("x"), Negate::new(Symbol::new("y")));
        let expected = Power::new(
            Symbol::new("x"),
            Product::new(vec![
                Negate::new(Number::new_node(1.0)),
                Symbol::new("y"),
            ]),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_preserve_zero_exponent() {
        let mut output = Power::new(Symbol::new("x"), Number::new_node(0.0));
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_negative_symbolic_coefficient() {
        let mut output = Power::new(
            Number::new_node(2.0),
            Product::new(vec![
                Negate::new(Number::new_node(3.0)),
                Symbol::new("x"),
            ]),
        );
        let expected = Division::new(
            Number::new_node(1.0),
            Power::new(
                Number::new_node(2.0),
                Product::new(vec![Number::new_node(3.0), Symbol::new("x")]),
            ),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_normalize_exponent_before_base_rewrite() {
        let mut output = Power::new(
            Symbol::new("x"),
            Sum::new(vec![
                Number::new_node(2.0),
                Negate::new(Number::new_node(3.0)),
            ]),
        );
        let expected = Division::new(Number::new_node(1.0), Symbol::new("x"));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn power_zero_base_negative_exponent() {
        let mut output = Power::new(
            Number::new_node(0.0),
            Negate::new(Number::new_node(1.0)),
        );

        assert!(output.normalize().is_err());
    }
}
