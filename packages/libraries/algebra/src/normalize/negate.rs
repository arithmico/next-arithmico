use std::mem;

use evaluator::Error;
use node::{Negate, Node, Number, Product};

use crate::normalize::{NormalizeNode, create_number, get_number_value};

impl NormalizeNode for Negate {
    fn normalize_node(&mut self) -> Result<Option<Node>, Error> {
        // preserves negative numerical constants and simplifies double negations
        if let Some(value) = get_number_value(self.value.as_ref()) {
            // normalizes -(0.0) to 0.0
            if value == 0.0 {
                return Ok(Some(Number::new_node(0.0)));
            }

            // preserves Negate(Number) as the representation of negative numbers
            if let Node::Number(_) = self.value.as_ref() {
                return Ok(None);
            }

            // normalizes -(-v) to v
            return Ok(Some(create_number(-value)));
        }

        let value = mem::replace(self.value.as_mut(), Number::new_node(0.0));

        let Node::Product(mut product) = value else {
            return Ok(Some(Product::new(vec![
                Negate::new(Number::new_node(1.0)),
                value,
            ])));
        };

        // negates the coefficient of an already normalized product
        match product.elements.first().and_then(get_number_value) {
            Some(-1.0) => {
                product.elements.remove(0);
            }
            Some(value) => {
                product.elements[0] = create_number(-value);
            }
            None => {
                product
                    .elements
                    .insert(0, Negate::new(Number::new_node(1.0)));
            }
        }

        // collapses redundant single-factor products
        match product.elements.len() {
            1 => Ok(product.elements.pop()),
            _ => Ok(Some(product.into())),
        }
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
