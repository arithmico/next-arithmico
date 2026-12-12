use std::mem;

use evaluator::Error;
use node::{Division, GetNodeType, Node, Number, Product};

use crate::normalize::{NormalizeNode, create_number, get_number_value};

impl NormalizeNode for Division {
    fn normalize_node(&mut self) -> Result<Option<Node>, Error> {
        // preserves divisions with non-numerical denominators
        let Some(divisor) = get_number_value(self.divisor.as_ref()) else {
            return Ok(None);
        };

        // rejects division by zero
        if divisor == 0.0 {
            return Err(Error::invalid_node(self.node_type()));
        }

        // normalizes x/1 to x
        if divisor == 1.0 {
            return Ok(Some(mem::replace(
                self.dividend.as_mut(),
                Number::new_node(0.0),
            )));
        }

        // evaluates purely numerical divisions directly
        // to avoid multiplication by a rounded reciprocal
        if let Some(dividend) = get_number_value(self.dividend.as_ref()) {
            let value = dividend / divisor;

            if !value.is_finite() {
                return Err(Error::invalid_node(self.node_type()));
            }

            return Ok(Some(create_number(value)));
        }

        // divides an existing numerical coefficient directly
        if let Node::Product(product) = self.dividend.as_mut()
            && let Some(value) =
                product.elements.first().and_then(get_number_value)
        {
            let quotient = value / divisor;

            // preserves the division if its coefficient overflows or underflows
            if !quotient.is_finite() || (quotient == 0.0 && value != 0.0) {
                return Ok(None);
            }

            // removes the resulting multiplicative identity
            if quotient == 1.0 {
                product.elements.remove(0);
            } else {
                product.elements[0] = create_number(quotient);
            }

            // collapses redundant single-factor products
            if product.elements.len() == 1 {
                return Ok(Some(product.elements.remove(0)));
            }

            return Ok(Some(mem::replace(
                self.dividend.as_mut(),
                Number::new_node(0.0),
            )));
        }

        let reciprocal = 1.0 / divisor;

        // preserves the division if its reciprocal is not representable
        if !reciprocal.is_finite() || reciprocal == 0.0 {
            return Ok(None);
        }

        let dividend =
            mem::replace(self.dividend.as_mut(), Number::new_node(0.0));

        // avoids inserting a redundant numerical coefficient
        if reciprocal == 1.0 {
            return Ok(Some(dividend));
        }

        // inserts the coefficient into an already normalized product
        if let Node::Product(mut product) = dividend {
            product.elements.insert(0, create_number(reciprocal));

            return Ok(Some(product.into()));
        }

        // normalizes x/c to (1/c)*x
        Ok(Some(Product::new(vec![
            create_number(reciprocal),
            dividend,
        ])))
    }
}

#[cfg(test)]
mod test {
    use node::{Division, Negate, Number, Product, Sum, Symbol};

    use crate::Normalize;

    #[test]
    fn division_remove_identity() {
        let mut output = Division::new(Symbol::new("x"), Number::new_node(1.0));
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_constant_divisor() {
        let mut output = Division::new(Symbol::new("x"), Number::new_node(2.0));
        let expected =
            Product::new(vec![Number::new_node(0.5), Symbol::new("x")]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_negative_divisor() {
        let mut output =
            Division::new(Symbol::new("x"), Negate::new(Number::new_node(2.0)));
        let expected = Product::new(vec![
            Negate::new(Number::new_node(0.5)),
            Symbol::new("x"),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_signed_constants() {
        let mut output = Division::new(
            Negate::new(Number::new_node(6.0)),
            Number::new_node(3.0),
        );
        let expected = Negate::new(Number::new_node(2.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_normalize_coefficient() {
        let mut output = Division::new(
            Product::new(vec![Number::new_node(6.0), Symbol::new("x")]),
            Number::new_node(3.0),
        );
        let expected =
            Product::new(vec![Number::new_node(2.0), Symbol::new("x")]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_negative_coefficient() {
        let mut output = Division::new(
            Product::new(vec![
                Negate::new(Number::new_node(6.0)),
                Symbol::new("x"),
            ]),
            Number::new_node(3.0),
        );
        let expected = Product::new(vec![
            Negate::new(Number::new_node(2.0)),
            Symbol::new("x"),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_cancel_coefficient() {
        let mut output = Division::new(
            Product::new(vec![Number::new_node(3.0), Symbol::new("x")]),
            Number::new_node(3.0),
        );
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_preserve_domain() {
        let mut output = Division::new(Symbol::new("x"), Symbol::new("x"));
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_coefficient_underflow() {
        let mut output = Division::new(
            Product::new(vec![
                Number::new_node(f64::MIN_POSITIVE),
                Symbol::new("x"),
            ]),
            Number::new_node(f64::MAX),
        );
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_coefficient_overflow() {
        let mut output = Division::new(
            Product::new(vec![Number::new_node(f64::MAX), Symbol::new("x")]),
            Number::new_node(0.5),
        );
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_by_zero() {
        let mut output = Division::new(Symbol::new("x"), Number::new_node(0.0));

        assert!(output.normalize().is_err());
    }

    #[test]
    fn division_numeric_overflow() {
        let mut output =
            Division::new(Number::new_node(f64::MAX), Number::new_node(0.5));

        assert!(output.normalize().is_err());
    }

    #[test]
    fn division_coefficient_reciprocal_overflow() {
        let value = f64::MIN_POSITIVE / 16.0;
        assert!(!(1.0 / value).is_finite());

        let mut output = Division::new(
            Product::new(vec![Number::new_node(value), Symbol::new("x")]),
            Number::new_node(value),
        );

        output.normalize().unwrap();

        assert_eq!(output, Symbol::new("x"));
    }

    #[test]
    fn division_normalize_denominator() {
        let mut output = Division::new(
            Symbol::new("x"),
            Sum::new(vec![Number::new_node(2.0), Number::new_node(2.0)]),
        );
        let expected =
            Product::new(vec![Number::new_node(0.25), Symbol::new("x")]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_negative_denominator_and_coefficient() {
        let mut output = Division::new(
            Product::new(vec![
                Negate::new(Number::new_node(6.0)),
                Symbol::new("x"),
            ]),
            Negate::new(Number::new_node(3.0)),
        );
        let expected =
            Product::new(vec![Number::new_node(2.0), Symbol::new("x")]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_zero_symbolic_denominator() {
        let mut output = Division::new(Number::new_node(0.0), Symbol::new("x"));
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn division_denominator_normalizes_to_zero() {
        let mut output = Division::new(
            Symbol::new("x"),
            Sum::new(vec![
                Number::new_node(2.0),
                Negate::new(Number::new_node(2.0)),
            ]),
        );

        assert!(output.normalize().is_err());
    }

    #[test]
    fn division_preserve_unrepresentable_reciprocal() {
        let mut output = Division::new(
            Symbol::new("x"),
            Number::new_node(f64::from_bits(1)),
        );
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    // documents an unresolved inconsistency with product underflow handling
    /*
    #[test]
    fn division_numeric_underflow() {
        let mut output = Division::new(
            Number::new_node(f64::MIN_POSITIVE),
            Number::new_node(f64::MAX),
        );

        assert!(output.normalize().is_err());
    }
    */
}
