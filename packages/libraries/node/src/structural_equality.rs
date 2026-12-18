use std::collections::VecDeque;

use crate::Node;

pub trait StructuralEq {
    fn structurally_equal(&self, other: &Self) -> bool;
}

impl StructuralEq for Node {
    fn structurally_equal(&self, other: &Self) -> bool {
        let mut pending = VecDeque::from([(self, other)]);

        while let Some((left, right)) = pending.pop_back() {
            match (left, right) {
                (Node::Number(left), Node::Number(right))
                    if left.value == right.value => {}
                (Node::Symbol(left), Node::Symbol(right))
                    if left.name == right.name => {}
                (Node::Boolean(left), Node::Boolean(right))
                    if left.value == right.value => {}
                (Node::Negate(left), Node::Negate(right)) => {
                    pending
                        .push_back((left.value.as_ref(), right.value.as_ref()));
                }
                (Node::Sum(left), Node::Sum(right))
                    if left.elements.len() == right.elements.len() =>
                {
                    pending.extend(
                        left.elements.iter().zip(&right.elements).rev(),
                    );
                }
                (Node::Product(left), Node::Product(right))
                    if left.elements.len() == right.elements.len() =>
                {
                    pending.extend(
                        left.elements.iter().zip(&right.elements).rev(),
                    );
                }
                (Node::Tensor(left), Node::Tensor(right))
                    if left.shape == right.shape
                        && left.elements.len() == right.elements.len() =>
                {
                    pending.extend(
                        left.elements.iter().zip(&right.elements).rev(),
                    );
                }
                (Node::Division(left), Node::Division(right)) => {
                    pending.push_back((
                        left.divisor.as_ref(),
                        right.divisor.as_ref(),
                    ));
                    pending.push_back((
                        left.dividend.as_ref(),
                        right.dividend.as_ref(),
                    ));
                }
                (Node::Power(left), Node::Power(right)) => {
                    pending.push_back((
                        left.exponent.as_ref(),
                        right.exponent.as_ref(),
                    ));
                    pending
                        .push_back((left.base.as_ref(), right.base.as_ref()));
                }
                (Node::Function(left), Node::Function(right))
                    if left.signature == right.signature =>
                {
                    pending.push_back((
                        left.expression.as_ref(),
                        right.expression.as_ref(),
                    ));
                }
                (Node::FunctionCall(left), Node::FunctionCall(right))
                    if left.arguments.len() == right.arguments.len() =>
                {
                    pending.push_back((
                        left.target.as_ref(),
                        right.target.as_ref(),
                    ));
                    pending.extend(
                        left.arguments.iter().zip(&right.arguments).rev(),
                    );
                }
                (Node::And(left), Node::And(right))
                    if left.elements.len() == right.elements.len() =>
                {
                    pending.extend(
                        left.elements.iter().zip(right.elements.iter()),
                    );
                }
                (Node::Or(left), Node::Or(right))
                    if left.elements.len() == right.elements.len() =>
                {
                    pending.extend(
                        left.elements.iter().zip(right.elements.iter()),
                    );
                }
                (Node::Equals(left), Node::Equals(right)) => {
                    pending
                        .push_back((left.right.as_ref(), right.right.as_ref()));
                    pending
                        .push_back((left.left.as_ref(), right.left.as_ref()));
                }
                (Node::LessThan(left), Node::LessThan(right)) => {
                    pending
                        .push_back((left.right.as_ref(), right.right.as_ref()));
                    pending
                        .push_back((left.left.as_ref(), right.left.as_ref()));
                }
                (
                    Node::LessThanOrEquals(left),
                    Node::LessThanOrEquals(right),
                ) => {
                    pending
                        .push_back((left.right.as_ref(), right.right.as_ref()));
                    pending
                        .push_back((left.left.as_ref(), right.left.as_ref()));
                }
                (Node::GreaterThan(left), Node::GreaterThan(right)) => {
                    pending
                        .push_back((left.right.as_ref(), right.right.as_ref()));
                    pending
                        .push_back((left.left.as_ref(), right.left.as_ref()));
                }
                (
                    Node::GreaterThanOrEquals(left),
                    Node::GreaterThanOrEquals(right),
                ) => {
                    pending
                        .push_back((left.right.as_ref(), right.right.as_ref()));
                    pending
                        .push_back((left.left.as_ref(), right.left.as_ref()));
                }
                (Node::Definition(left), Node::Definition(right))
                    if left.symbol == right.symbol =>
                {
                    pending.push_back((
                        left.expression.as_ref(),
                        right.expression.as_ref(),
                    ));
                }
                (Node::Factorial(left), Node::Factorial(right)) => {
                    pending
                        .push_back((left.value.as_ref(), right.value.as_ref()));
                }
                (Node::DataFrame(left), Node::DataFrame(right))
                    if left.headers.len() == right.headers.len()
                        && left.data.len() == right.data.len() =>
                {
                    for (left, right) in left
                        .headers
                        .iter()
                        .zip(&right.headers)
                        .chain(left.data.iter().zip(&right.data))
                        .rev()
                    {
                        match (left, right) {
                            (Some(left), Some(right)) => {
                                pending.push_back((left, right));
                            }
                            (None, None) => {}
                            _ => return false,
                        }
                    }
                }
                // falls back for all other cases
                _ => return false,
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        And, Boolean, DataFrame, Division, Equals, Factorial, GreaterThan,
        GreaterThanOrEquals, LessThan, LessThanOrEquals, Negate, Node, Number,
        Or, Power, Product, Sum, Symbol,
    };

    use super::StructuralEq;

    #[test]
    fn primitive_nodes() {
        assert!(
            Number::new_node(2.0).structurally_equal(&Number::new_node(2.0))
        );
        assert!(
            !Number::new_node(2.0).structurally_equal(&Number::new_node(3.0))
        );

        assert!(Symbol::new("x").structurally_equal(&Symbol::new("x")));
        assert!(!Symbol::new("x").structurally_equal(&Symbol::new("y")));

        assert!(Boolean::new(true).structurally_equal(&Boolean::new(true)));
        assert!(!Boolean::new(true).structurally_equal(&Boolean::new(false)));

        assert!(!Number::new_node(1.0).structurally_equal(&Boolean::new(true)));
    }

    #[test]
    fn unary_nodes() {
        let left = Negate::new(Symbol::new("x"));
        let right = Negate::new(Symbol::new("x"));
        assert!(left.structurally_equal(&right));

        let right = Negate::new(Symbol::new("y"));
        assert!(!left.structurally_equal(&right));

        let left = Factorial::new(Number::new_node(3.0));
        let right = Factorial::new(Number::new_node(3.0));
        assert!(left.structurally_equal(&right));

        let right = Factorial::new(Number::new_node(4.0));
        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn sum_and_product() {
        let left = Sum::new(vec![Symbol::new("x"), Symbol::new("y")]);

        let right = Sum::new(vec![Symbol::new("x"), Symbol::new("y")]);
        assert!(left.structurally_equal(&right));

        let right = Sum::new(vec![Symbol::new("y"), Symbol::new("x")]);
        assert!(!left.structurally_equal(&right));

        let right = Sum::new(vec![Symbol::new("x")]);
        assert!(!left.structurally_equal(&right));

        let left = Product::new(vec![Symbol::new("x"), Symbol::new("y")]);

        let right = Product::new(vec![Symbol::new("x"), Symbol::new("y")]);
        assert!(left.structurally_equal(&right));

        let right = Product::new(vec![Symbol::new("y"), Symbol::new("x")]);
        assert!(!left.structurally_equal(&right));

        let right = Product::new(vec![Symbol::new("x")]);
        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn division_and_power() {
        let left = Division::new(Symbol::new("x"), Symbol::new("y"));

        let right = Division::new(Symbol::new("x"), Symbol::new("y"));
        assert!(left.structurally_equal(&right));

        let right = Division::new(Symbol::new("y"), Symbol::new("x"));
        assert!(!left.structurally_equal(&right));

        let left = Power::new(Symbol::new("x"), Number::new_node(2.0));

        let right = Power::new(Symbol::new("x"), Number::new_node(2.0));
        assert!(left.structurally_equal(&right));

        let right = Power::new(Symbol::new("x"), Number::new_node(3.0));
        assert!(!left.structurally_equal(&right));

        let right = Power::new(Symbol::new("y"), Number::new_node(2.0));
        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn logical_nodes() {
        let left = And::new(vec![Boolean::new(true), Boolean::new(false)]);

        let right = And::new(vec![Boolean::new(true), Boolean::new(false)]);
        assert!(left.structurally_equal(&right));

        let right = And::new(vec![Boolean::new(false), Boolean::new(true)]);
        assert!(!left.structurally_equal(&right));

        let right = And::new(vec![Boolean::new(true)]);
        assert!(!left.structurally_equal(&right));

        let left = Or::new(vec![Boolean::new(true), Boolean::new(false)]);

        let right = Or::new(vec![Boolean::new(true), Boolean::new(false)]);
        assert!(left.structurally_equal(&right));

        let right = Or::new(vec![Boolean::new(false), Boolean::new(true)]);
        assert!(!left.structurally_equal(&right));

        let right = Or::new(vec![Boolean::new(true)]);
        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn comparison_nodes() {
        let constructors: [fn(Node, Node) -> Node; 5] = [
            Equals::new,
            LessThan::new,
            LessThanOrEquals::new,
            GreaterThan::new,
            GreaterThanOrEquals::new,
        ];

        for constructor in constructors {
            let left = constructor(Symbol::new("x"), Symbol::new("y"));

            let right = constructor(Symbol::new("x"), Symbol::new("y"));
            assert!(left.structurally_equal(&right));

            let right = constructor(Symbol::new("y"), Symbol::new("x"));
            assert!(!left.structurally_equal(&right));

            let right = constructor(Symbol::new("x"), Symbol::new("z"));
            assert!(!left.structurally_equal(&right));
        }

        let left = LessThan::new(Symbol::new("x"), Symbol::new("y"));
        let right = GreaterThan::new(Symbol::new("x"), Symbol::new("y"));

        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn data_frame() {
        let left = DataFrame::new_node(
            vec![Some(Symbol::new("x")), None],
            vec![Some(Number::new_node(1.0)), None],
        )
        .unwrap();

        let right = left.clone();
        assert!(left.structurally_equal(&right));

        let right = DataFrame::new_node(
            vec![Some(Symbol::new("y")), None],
            vec![Some(Number::new_node(1.0)), None],
        )
        .unwrap();
        assert!(!left.structurally_equal(&right));

        let right = DataFrame::new_node(
            vec![Some(Symbol::new("x")), None],
            vec![Some(Number::new_node(2.0)), None],
        )
        .unwrap();
        assert!(!left.structurally_equal(&right));

        let right = DataFrame::new_node(
            vec![Some(Symbol::new("x")), None],
            vec![Some(Number::new_node(1.0)), Some(Number::new_node(0.0))],
        )
        .unwrap();
        assert!(!left.structurally_equal(&right));

        let right = DataFrame::new_node(
            vec![Some(Symbol::new("x"))],
            vec![Some(Number::new_node(1.0)), None],
        )
        .unwrap();
        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn structural_not_algebraic_equality() {
        let left = Product::new(vec![Symbol::new("x"), Symbol::new("x")]);
        let right = Power::new(Symbol::new("x"), Number::new_node(2.0));

        assert!(!left.structurally_equal(&right));

        let left = Sum::new(vec![Number::new_node(2.0), Number::new_node(3.0)]);
        let right = Number::new_node(5.0);

        assert!(!left.structurally_equal(&right));
    }

    #[test]
    fn deeply_nested_nodes() {
        const DEPTH: usize = 10_000;

        let mut left = Symbol::new("x");
        let mut right = Symbol::new("x");
        let mut different = Symbol::new("y");

        for _ in 0..DEPTH {
            left = Negate::new(left);
            right = Negate::new(right);
            different = Negate::new(different);
        }

        let equal = left.structurally_equal(&right);
        let unequal = !left.structurally_equal(&different);

        assert!(equal);
        assert!(unequal);
    }
}
