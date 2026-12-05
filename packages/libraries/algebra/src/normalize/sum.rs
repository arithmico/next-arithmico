use std::mem;

use evaluator::Error;
use node::{GetNodeType, Node, Number, Sum};

use crate::normalize::{
    NormalizeNode, as_number_value, create_normalized_node_from_number,
};

impl NormalizeNode for Sum {
    fn normalize_node(node: &mut Node) -> Result<(), Error> {
        let Node::Sum(sum) = node else {
            return Err(Error::unreachable());
        };

        let mut elements = Vec::with_capacity(sum.elements.len());
        let mut constant = 0.0;

        // flattens nested sums and combines numerical summands
        for element in mem::take(&mut sum.elements) {
            match element {
                Node::Sum(inner) => {
                    for element in inner.elements {
                        if let Some(value) = as_number_value(&element) {
                            constant += value;
                        } else {
                            elements.push(element);
                        }
                    }
                }

                other if let Some(value) = as_number_value(&other) => {
                    constant += value
                }

                other => elements.push(other),
            }
        }

        // rejects non-finite results of constant folding
        if !constant.is_finite() {
            return Err(Error::invalid_node(node.node_type()));
        }

        // places the constant term last and removes the additive identity
        if constant != 0.0 {
            elements.push(create_normalized_node_from_number(constant));
        }

        // replaces empty sums with 0 and single-element sums with their element
        match elements.len() {
            0 => *node = Number::new_node(0.0),
            1 => *node = elements.remove(0),
            _ => sum.elements = elements,
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use node::{Negate, Number, Sum, Symbol};

    use crate::Normalize;

    #[test]
    fn sum_flatten() {
        let mut output = Sum::new(vec![
            Symbol::new("x"),
            Sum::new(vec![Symbol::new("y"), Symbol::new("z")]),
        ]);
        let expected = Sum::new(vec![
            Symbol::new("x"),
            Symbol::new("y"),
            Symbol::new("z"),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_combine_constants() {
        let mut output = Sum::new(vec![
            Number::new_node(2.0),
            Symbol::new("x"),
            Number::new_node(3.0),
        ]);
        let expected = Sum::new(vec![Symbol::new("x"), Number::new_node(5.0)]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_combine_signed_constants() {
        let mut output = Sum::new(vec![
            Number::new_node(2.0),
            Symbol::new("x"),
            Negate::new(Number::new_node(5.0)),
        ]);
        let expected = Sum::new(vec![
            Symbol::new("x"),
            Negate::new(Number::new_node(3.0)),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_remove_identity() {
        let mut output =
            Sum::new(vec![Symbol::new("x"), Number::new_node(0.0)]);
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_cancel_constants() {
        let mut output = Sum::new(vec![
            Number::new_node(2.0),
            Symbol::new("x"),
            Negate::new(Number::new_node(2.0)),
        ]);
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_empty() {
        let mut output = Sum::new(vec![]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_one_child() {
        let mut output = Sum::new(vec![Symbol::new("x")]);
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_overflow() {
        let mut output = Sum::new(vec![
            Number::new_node(f64::MAX),
            Number::new_node(f64::MAX),
        ]);

        assert!(output.normalize().is_err());
    }

    #[test]
    fn sum_numeric_cancellation() {
        let mut output = Sum::new(vec![
            Number::new_node(5.0),
            Negate::new(Number::new_node(5.0)),
        ]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn sum_flatten_signed_constants() {
        let mut output = Sum::new(vec![
            Number::new_node(2.0),
            Sum::new(vec![
                Symbol::new("x"),
                Negate::new(Number::new_node(7.0)),
            ]),
            Symbol::new("y"),
        ]);
        let expected = Sum::new(vec![
            Symbol::new("x"),
            Symbol::new("y"),
            Negate::new(Number::new_node(5.0)),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }
}
