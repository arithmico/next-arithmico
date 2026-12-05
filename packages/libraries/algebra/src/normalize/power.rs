use std::mem;

use evaluator::Error;
use node::{Division, Node, NodeType, Number, Power};

use crate::normalize::{
    NormalizeNode, as_number_value, create_normalized_node_from_number,
};

impl NormalizeNode for Power {
    fn normalize_node(node: &mut Node) -> Result<(), Error> {
        let Node::Power(power) = node else {
            return Err(Error::unreachable());
        };

        let exponent = as_number_value(power.exponent.as_ref());

        // normalizes x^1 to x
        if exponent == Some(1.0) {
            *node = mem::replace(power.base.as_mut(), Number::new_node(0.0));

            return Ok(());
        }

        // checks whether the base is strictly positive
        let positive_base = as_number_value(power.base.as_ref())
            .is_some_and(|value| value > 0.0);

        // checks whether the exponent is strictly negative
        let negative_exponent = exponent.is_some_and(|value| value < 0.0);

        // preserves the domain when transforming symbolic negative exponents
        if !positive_base && !negative_exponent {
            return Ok(());
        }

        // extracts an explicit negative sign from the exponent
        let exponent = match power.exponent.as_mut() {
            Node::Negate(negate) => {
                mem::replace(negate.value.as_mut(), Number::new_node(0.0))
            }

            Node::Product(product) => {
                let Some(value) =
                    product.elements.first().and_then(as_number_value)
                else {
                    return Ok(());
                };

                if value >= 0.0 {
                    return Ok(());
                }

                // removes the negative sign from the coefficient
                if value == -1.0 {
                    product.elements.remove(0);
                } else {
                    product.elements[0] =
                        create_normalized_node_from_number(-value);
                }

                // collapses redundant single-factor products
                match product.elements.len() {
                    1 => product.elements.remove(0),
                    _ => mem::replace(
                        power.exponent.as_mut(),
                        Number::new_node(0.0),
                    ),
                }
            }

            _ => return Ok(()),
        };

        let base = mem::replace(power.base.as_mut(), Number::new_node(0.0));

        // constructs an already normalized denominator
        let divisor = if as_number_value(&exponent) == Some(1.0) {
            base
        } else {
            Power::new(base, exponent)
        };

        // evaluates a numerical reciprocal directly
        if let Some(value) = as_number_value(&divisor) {
            if value == 0.0 {
                return Err(Error::invalid_node(NodeType::Division));
            }

            let reciprocal = 1.0 / value;

            if !reciprocal.is_finite() {
                return Err(Error::invalid_node(NodeType::Division));
            }

            *node = create_normalized_node_from_number(reciprocal);

            return Ok(());
        }

        // normalizes x^(-a) to 1/x^a
        *node = Division::new(Number::new_node(1.0), divisor);

        Ok(())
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
    fn power_unknown_base_negative_fractional() {
        let mut output =
            Power::new(Symbol::new("x"), Negate::new(Number::new_node(0.5)));
        let expected = Division::new(
            Number::new_node(1.0),
            Power::new(Symbol::new("x"), Number::new_node(0.5)),
        );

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
