use std::mem;

use evaluator::Error;
use node::{Negate, Node, Number, Product};

use crate::normalize::{
    NormalizeNode, as_number_value, create_normalized_node_from_number,
};

impl NormalizeNode for Negate {
    fn normalize_node(node: &mut Node) -> Result<(), Error> {
        let Node::Negate(negate) = node else {
            return Err(Error::unreachable());
        };

        // preserves negative numerical constants and simplifies double negations
        if let Some(value) = as_number_value(negate.value.as_ref()) {
            // normalizes -(0.0) to 0.0
            if value == 0.0 {
                *node = Number::new_node(0.0);

                return Ok(());
            }

            // preserves Negate(Number) as the representation of negative numbers
            if let Node::Number(_) = negate.value.as_ref() {
                return Ok(());
            }

            // normalizes -(-v) to v
            *node = create_normalized_node_from_number(-value);

            return Ok(());
        }

        let value = mem::replace(negate.value.as_mut(), Number::new_node(0.0));

        let Node::Product(mut product) = value else {
            *node =
                Product::new(vec![Negate::new(Number::new_node(1.0)), value]);

            return Ok(());
        };

        // negates the coefficient of an already normalized product
        match product.elements.first().and_then(as_number_value) {
            Some(-1.0) => {
                product.elements.remove(0);
            }
            Some(value) => {
                product.elements[0] =
                    create_normalized_node_from_number(-value);
            }
            None => {
                product
                    .elements
                    .insert(0, Negate::new(Number::new_node(1.0)));
            }
        }

        // collapses redundant single-factor products
        *node = match product.elements.len() {
            1 => product.elements.remove(0),
            _ => product.into(),
        };

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use node::{Negate, Number, Product, Sum, Symbol};

    use crate::Normalize;

    #[test]
    fn negate_number() {
        let mut output = Negate::new(Number::new_node(2.0));
        let expected = Negate::new(Number::new_node(2.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn negate_zero() {
        let mut output = Negate::new(Number::new_node(0.0));
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn negate_negative_number() {
        let mut output = Negate::new(Negate::new(Number::new_node(2.0)));
        let expected = Number::new_node(2.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn negate_symbol() {
        let mut output = Negate::new(Symbol::new("x"));
        let expected = Product::new(vec![
            Negate::new(Number::new_node(1.0)),
            Symbol::new("x"),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn negate_negate() {
        let mut output = Negate::new(Negate::new(Symbol::new("x")));
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn negate_4_times() {
        let mut output = Negate::new(Negate::new(Negate::new(Negate::new(
            Symbol::new("x"),
        ))));
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn negate_product() {
        let mut output = Negate::new(Product::new(vec![
            Number::new_node(2.0),
            Symbol::new("x"),
        ]));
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
    fn negate_sum() {
        let mut output =
            Negate::new(Sum::new(vec![Symbol::new("x"), Symbol::new("y")]));
        let expected = Product::new(vec![
            Negate::new(Number::new_node(1.0)),
            Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }
}
