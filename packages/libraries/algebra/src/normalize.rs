mod division;
mod negate;
mod number;
mod power;
mod product;
mod sum;

use std::ops::ControlFlow;

use evaluator::Error;
use node::{Negate, Node, NodeVisitorMut, Number};
use trace::{Tracable, TracableMut};

use crate::sealed::Sealed;

#[allow(private_bounds)]
pub trait Normalize: Sealed {
    fn normalize(&mut self) -> Result<(), Error>;
}

impl Normalize for Node {
    fn normalize(&mut self) -> Result<(), Error> {
        let mut visitor = NormalizeVisitor::new();

        match self.visit_post_order_mut(&mut visitor) {
            ControlFlow::Continue(_) => (),
            ControlFlow::Break(err) => {
                return Err(err.with_optional_new_frame(self.hull()));
            }
        }

        Ok(())
    }
}

struct NormalizeVisitor;

impl NormalizeVisitor {
    pub fn new() -> Self {
        Self
    }
}

impl NodeVisitorMut for NormalizeVisitor {
    type Break = Error;

    fn visit(&mut self, node: &mut Node) -> ControlFlow<Self::Break, ()> {
        match normalize(node) {
            Ok(_) => ControlFlow::Continue(()),
            Err(err) => ControlFlow::Break(err),
        }
    }
}

trait NormalizeNode {
    fn normalize_node(&mut self) -> Result<Option<Node>, Error>;
}

fn normalize(node: &mut Node) -> Result<(), Error> {
    let replacement = match node {
        Node::Number(number) => number.normalize_node(),
        Node::Negate(negate) => negate.normalize_node(),
        Node::Sum(sum) => sum.normalize_node(),
        Node::Product(product) => product.normalize_node(),
        Node::Division(division) => division.normalize_node(),
        Node::Power(power) => power.normalize_node(),
        _ => Ok(None),
    }?;

    // replaces the node if normalization changes its representation
    if let Some(replacement) = replacement {
        *node = replacement;
    }

    Ok(())
}

fn structurally_equal(left: &Node, right: &Node) -> bool {
    // compares elements independently of trace metadata
    let equal_elements = |left: &[Node], right: &[Node]| {
        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(left, right)| structurally_equal(left, right))
    };

    match (left, right) {
        (Node::Number(left), Node::Number(right)) => left.value == right.value,

        (Node::Symbol(left), Node::Symbol(right)) => left.name == right.name,

        (Node::Negate(left), Node::Negate(right)) => {
            structurally_equal(&left.value, &right.value)
        }

        (Node::Sum(left), Node::Sum(right)) => {
            equal_elements(&left.elements, &right.elements)
        }

        (Node::Product(left), Node::Product(right)) => {
            equal_elements(&left.elements, &right.elements)
        }

        (Node::Division(left), Node::Division(right)) => {
            structurally_equal(&left.dividend, &right.dividend)
                && structurally_equal(&left.divisor, &right.divisor)
        }

        (Node::Power(left), Node::Power(right)) => {
            structurally_equal(&left.base, &right.base)
                && structurally_equal(&left.exponent, &right.exponent)
        }

        // falls back to the existing node equality for other node types
        _ => left == right,
    }
}

fn is_everywhere_defined(node: &Node) -> bool {
    match node {
        Node::Number(_) | Node::Symbol(_) => true,

        Node::Negate(negate) => is_everywhere_defined(negate.value.as_ref()),

        Node::Sum(sum) => sum.elements.iter().all(is_everywhere_defined),

        Node::Product(product) => {
            product.elements.iter().all(is_everywhere_defined)
        }

        Node::Division(division) => {
            // accepts divisions by non-zero numerical constants
            get_number_value(division.divisor.as_ref())
                .is_some_and(|value| value != 0.0)
                && is_everywhere_defined(division.dividend.as_ref())
        }

        Node::Power(power) => {
            // accepts real powers of strictly positive numerical bases
            if get_number_value(power.base.as_ref())
                .is_some_and(|value| value > 0.0)
            {
                return is_everywhere_defined(power.exponent.as_ref());
            }

            // accepts positive integer powers of everywhere defined bases
            get_number_value(power.exponent.as_ref())
                .is_some_and(|value| value > 0.0 && value.fract() == 0.0)
                && is_everywhere_defined(power.base.as_ref())
        }

        // conservatively rejects unsupported node types
        _ => false,
    }
}

fn get_number_value(node: &Node) -> Option<f64> {
    match node {
        // extracts a non-negative numerical constant
        Node::Number(number) => Some(number.value),

        // extracts a negative numerical constant
        Node::Negate(negate) => {
            let Node::Number(number) = negate.value.as_ref() else {
                return None;
            };

            Some(-number.value)
        }

        _ => None,
    }
}

fn create_number(value: f64) -> Node {
    // normalizes -0.0 to 0.0
    if value == 0.0 {
        return Number::new_node(0.0);
    }

    // represents negative numbers as Negate(Number)
    if value < 0.0 {
        return Negate::new(Number::new_node(-value));
    }

    Number::new_node(value)
}

#[cfg(test)]
mod tests {
    use node::{Division, Power, Product, Sum, Symbol};

    use super::*;

    // symbol normalization

    #[test]
    fn symbol_preserve() {
        let mut output = Symbol::new("x");
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    // normalization normalization

    #[test]
    fn normalization_does_not_expand() {
        let mut output = Product::new(vec![
            Number::new_node(2.0),
            Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn normalization_does_not_collect_terms() {
        let mut output = Sum::new(vec![
            Product::new(vec![Number::new_node(2.0), Symbol::new("x")]),
            Product::new(vec![Number::new_node(3.0), Symbol::new("x")]),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn normalization_equivalent_monomials() {
        let mut left = Product::new(vec![
            Number::new_node(2.0),
            Symbol::new("x"),
            Symbol::new("y"),
            Number::new_node(3.0),
            Symbol::new("x"),
        ]);
        let mut right = Product::new(vec![
            Symbol::new("y"),
            Number::new_node(6.0),
            Power::new(Symbol::new("x"), Number::new_node(2.0)),
        ]);

        left.normalize().unwrap();
        right.normalize().unwrap();

        assert_eq!(left, right);
    }

    #[test]
    fn normalization_nested_post_order() {
        let mut output = Negate::new(Division::new(
            Product::new(vec![
                Number::new_node(6.0),
                Symbol::new("x"),
                Symbol::new("x"),
            ]),
            Sum::new(vec![Number::new_node(1.0), Number::new_node(2.0)]),
        ));
        let expected = Product::new(vec![
            Negate::new(Number::new_node(2.0)),
            Power::new(Symbol::new("x"), Number::new_node(2.0)),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn normalization_propagate_nested_error() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Division::new(Number::new_node(1.0), Number::new_node(0.0)),
        ]);

        assert!(output.normalize().is_err());
    }
}
