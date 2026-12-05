use std::mem;

use evaluator::Error;
use node::{GetNodeType, Node, Number, Power, Product, Sum};

use crate::normalize::{
    NormalizeNode, create_number, get_number_value, is_everywhere_defined,
    structurally_equal,
};

impl NormalizeNode for Product {
    fn normalize_node(&mut self) -> Result<Option<Node>, Error> {
        let mut factors = Vec::with_capacity(self.elements.len());
        let mut coefficient = 1.0;

        // flattens nested products and combines numerical factors
        for factor in mem::take(&mut self.elements) {
            match factor {
                Node::Product(inner) => {
                    for factor in inner.elements {
                        if let Some(value) = get_number_value(&factor) {
                            let result = coefficient * value;
                            if result == 0.0
                                && coefficient != 0.0
                                && value != 0.0
                            {
                                return Err(Error::invalid_node(
                                    self.node_type(),
                                ));
                            }
                            coefficient = result;
                        } else {
                            factors.push(factor);
                        }
                    }
                }

                other if let Some(value) = get_number_value(&other) => {
                    let result = coefficient * value;
                    if result == 0.0 && coefficient != 0.0 && value != 0.0 {
                        return Err(Error::invalid_node(self.node_type()));
                    }
                    coefficient = result;
                }

                other => factors.push(other),
            }
        }

        // rejects non-finite results of coefficient multiplication
        if !coefficient.is_finite() {
            return Err(Error::invalid_node(self.node_type()));
        }

        // combines powers with structurally equivalent bases
        let mut factors = combine_powers(factors)?;

        // combines numerical factors produced by power normalization
        let mut underflow = false;
        factors.retain(|factor| {
            if let Some(value) = get_number_value(factor) {
                let result = coefficient * value;
                underflow |=
                    result == 0.0 && coefficient != 0.0 && value != 0.0;
                coefficient = result;

                false
            } else {
                true
            }
        });

        // rejects overflow and underflow after combining powers
        if !coefficient.is_finite() || underflow {
            return Err(Error::invalid_node(self.node_type()));
        }

        // eliminates zero products only if all factors are everywhere defined
        if coefficient == 0.0 && factors.iter().all(is_everywhere_defined) {
            return Ok(Some(Number::new_node(0.0)));
        }

        // replaces purely numerical products with their coefficient
        if factors.is_empty() {
            return Ok(Some(create_number(coefficient)));
        }

        // orders symbol factors lexicographically by their bases
        if factors
            .iter()
            .all(|factor| get_symbol_base(factor).is_some())
        {
            factors.sort_by(|left, right| {
                get_symbol_base(left).cmp(&get_symbol_base(right))
            });
        }

        // places the numerical coefficient first and removes
        // the multiplicative identity
        if coefficient != 1.0 {
            factors.insert(0, create_number(coefficient));
        }

        // replaces single-factor products with their factor
        match factors.len() {
            1 => Ok(factors.pop()),
            _ => {
                self.elements = factors;

                Ok(None)
            }
        }
    }
}

fn combine_powers(factors: Vec<Node>) -> Result<Vec<Node>, Error> {
    let mut powers: Vec<(Node, Node)> = Vec::with_capacity(factors.len());

    for factor in factors {
        // represents each factor as a base-exponent pair
        let (base, exponent) = match factor {
            Node::Power(power) => (*power.base, *power.exponent),
            other => (other, Number::new_node(1.0)),
        };

        // finds an equivalent base whose exponents can be combined
        let existing =
            powers
                .iter_mut()
                .find(|(existing_base, existing_exponent)| {
                    structurally_equal(existing_base, &base)
                        && can_combine_powers(
                            &base,
                            existing_exponent,
                            &exponent,
                        )
                });

        if let Some((_, existing_exponent)) = existing {
            if let Some(left) = get_number_value(existing_exponent)
                && let Some(right) = get_number_value(&exponent)
            {
                let combined = left + right;

                // rejects non-finite results of exponent addition
                if !combined.is_finite() {
                    return Err(Error::invalid_node(node::NodeType::Sum));
                }

                // combines numerical exponents directly
                *existing_exponent = create_number(combined);
            } else {
                // symbolic exponent combination
                let previous =
                    mem::replace(existing_exponent, Number::new_node(0.0));

                let mut combined = Sum::new(vec![previous, exponent]);

                if let Node::Sum(sum) = &mut combined
                    && let Some(replacement) = sum.normalize_node()?
                {
                    combined = replacement;
                }

                *existing_exponent = combined;
            }
        } else {
            // preserves factors that cannot be combined
            powers.push((base, exponent));
        }
    }

    // reconstructs and normalizes the combined powers
    powers
        .into_iter()
        .map(|(base, exponent)| {
            // avoids constructing redundant powers with exponent 1
            if get_number_value(&exponent) == Some(1.0) {
                return Ok(base);
            }

            let mut combined = Power::new(base, exponent);

            // applies local power normalization
            if let Node::Power(power) = &mut combined
                && let Some(replacement) = power.normalize_node()?
            {
                return Ok(replacement);
            }

            Ok(combined)
        })
        .collect()
}

fn can_combine_powers(
    base: &Node,
    left_exponent: &Node,
    right_exponent: &Node,
) -> bool {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

    let left = get_number_value(left_exponent);
    let right = get_number_value(right_exponent);

    // prevents loss of precision when combining integer exponents
    if let (Some(left), Some(right)) = (left, right)
        && left.fract() == 0.0
        && right.fract() == 0.0
    {
        if left.abs() > MAX_SAFE_INTEGER || right.abs() > MAX_SAFE_INTEGER {
            return false;
        }

        let combined = left as i64 + right as i64;

        if combined.unsigned_abs() > MAX_SAFE_INTEGER as u64 {
            return false;
        }
    }

    // allows arbitrary real exponents for strictly positive numerical bases
    if get_number_value(base).is_some_and(|value| value > 0.0) {
        return true;
    }

    // restricts exponent combination for bases of unknown sign
    // to positive integer exponents to preserve mathematical domains
    let is_positive_integer = |value: Option<f64>| {
        value.is_some_and(|value| value > 0.0 && value.fract() == 0.0)
    };

    is_positive_integer(left) && is_positive_integer(right)
}

fn get_symbol_base(node: &Node) -> Option<&str> {
    // extracts the symbol from a factor or its power base
    match node {
        Node::Symbol(symbol) => Some(&symbol.name),
        Node::Power(power) => {
            let Node::Symbol(symbol) = power.base.as_ref() else {
                return None;
            };
            Some(&symbol.name)
        }
        _ => None,
    }
}

#[cfg(test)]
mod test {
    use node::{Division, Negate, Number, Power, Product, Sum, Symbol};

    use crate::Normalize;

    #[test]
    fn product_flatten() {
        let mut output = Product::new(vec![
            Symbol::new("x"),
            Product::new(vec![Symbol::new("y"), Symbol::new("z")]),
        ]);
        let expected = Product::new(vec![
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
    fn product_combine_constants() {
        let mut output = Product::new(vec![
            Number::new_node(2.0),
            Symbol::new("x"),
            Number::new_node(3.0),
        ]);
        let expected =
            Product::new(vec![Number::new_node(6.0), Symbol::new("x")]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_signed_constants() {
        let mut output = Product::new(vec![
            Negate::new(Number::new_node(2.0)),
            Symbol::new("x"),
            Negate::new(Number::new_node(3.0)),
        ]);
        let expected =
            Product::new(vec![Number::new_node(6.0), Symbol::new("x")]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_remove_identity() {
        let mut output =
            Product::new(vec![Number::new_node(1.0), Symbol::new("x")]);
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_empty() {
        let mut output = Product::new(vec![]);
        let expected = Number::new_node(1.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_one_child() {
        let mut output = Product::new(vec![Symbol::new("x")]);
        let expected = Symbol::new("x");

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_symbol() {
        let mut output =
            Product::new(vec![Number::new_node(0.0), Symbol::new("x")]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_sum() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
        ]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_power() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Power::new(
                Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
                Number::new_node(2.0),
            ),
        ]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_positive_base() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Power::new(Number::new_node(2.0), Symbol::new("x")),
        ]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_preserve_division_domain() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Division::new(Number::new_node(1.0), Symbol::new("x")),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_preserve_power_domain() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Power::new(Symbol::new("x"), Number::new_node(0.5)),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_zero_preserve_exponent_domain() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Power::new(
                Number::new_node(2.0),
                Division::new(Number::new_node(1.0), Symbol::new("x")),
            ),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_symbols() {
        let mut output = Product::new(vec![Symbol::new("x"), Symbol::new("x")]);
        let expected = Power::new(Symbol::new("x"), Number::new_node(2.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_symbol_and_power() {
        let mut output = Product::new(vec![
            Symbol::new("x"),
            Power::new(Symbol::new("x"), Number::new_node(2.0)),
        ]);
        let expected = Power::new(Symbol::new("x"), Number::new_node(3.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_powers() {
        let mut output = Product::new(vec![
            Power::new(Symbol::new("x"), Number::new_node(2.0)),
            Power::new(Symbol::new("x"), Number::new_node(3.0)),
        ]);
        let expected = Power::new(Symbol::new("x"), Number::new_node(5.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_sum_bases() {
        let mut output = Product::new(vec![
            Power::new(
                Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
                Number::new_node(2.0),
            ),
            Power::new(
                Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
                Number::new_node(3.0),
            ),
        ]);
        let expected = Power::new(
            Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
            Number::new_node(5.0),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_symbolic_exponents() {
        let mut output = Product::new(vec![
            Power::new(Number::new_node(2.0), Symbol::new("x")),
            Power::new(Number::new_node(2.0), Symbol::new("y")),
        ]);
        let expected = Power::new(
            Number::new_node(2.0),
            Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_fractional_exponents() {
        let mut output = Product::new(vec![
            Number::new_node(3.0),
            Power::new(Number::new_node(2.0), Number::new_node(0.5)),
            Power::new(Number::new_node(2.0), Number::new_node(0.5)),
        ]);
        let expected = Number::new_node(6.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_preserve_fractional_power_domain() {
        let mut output = Product::new(vec![
            Power::new(Symbol::new("x"), Number::new_node(0.5)),
            Power::new(Symbol::new("x"), Number::new_node(0.5)),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_preserve_symbolic_power_domain() {
        let mut output = Product::new(vec![
            Power::new(Symbol::new("x"), Symbol::new("y")),
            Power::new(Symbol::new("x"), Symbol::new("z")),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_preserve_exponent_precision() {
        let mut output = Product::new(vec![
            Power::new(
                Symbol::new("x"),
                Number::new_node(9_007_199_254_740_992.0),
            ),
            Symbol::new("x"),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_preserve_exponent_sum_precision() {
        let mut output = Product::new(vec![
            Power::new(
                Symbol::new("x"),
                Number::new_node(9_007_199_254_740_991.0),
            ),
            Symbol::new("x"),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_order_symbols() {
        let mut output = Product::new(vec![
            Symbol::new("z"),
            Symbol::new("x"),
            Symbol::new("y"),
        ]);
        let expected = Product::new(vec![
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
    fn product_order_powers() {
        let mut output = Product::new(vec![
            Power::new(Symbol::new("z"), Number::new_node(2.0)),
            Symbol::new("y"),
            Power::new(Symbol::new("x"), Number::new_node(3.0)),
        ]);
        let expected = Product::new(vec![
            Power::new(Symbol::new("x"), Number::new_node(3.0)),
            Symbol::new("y"),
            Power::new(Symbol::new("z"), Number::new_node(2.0)),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_normalize_monomial() {
        let mut output = Product::new(vec![
            Number::new_node(2.0),
            Symbol::new("y"),
            Symbol::new("x"),
            Negate::new(Number::new_node(3.0)),
            Power::new(Symbol::new("x"), Number::new_node(2.0)),
            Symbol::new("y"),
        ]);
        let expected = Product::new(vec![
            Negate::new(Number::new_node(6.0)),
            Power::new(Symbol::new("x"), Number::new_node(3.0)),
            Power::new(Symbol::new("y"), Number::new_node(2.0)),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_overflow() {
        let mut output = Product::new(vec![
            Number::new_node(f64::MAX),
            Number::new_node(2.0),
        ]);

        assert!(output.normalize().is_err());
    }

    #[test]
    fn product_underflow() {
        let mut output = Product::new(vec![
            Number::new_node(1e-200),
            Number::new_node(1e-200),
            Symbol::new("x"),
        ]);

        assert!(output.normalize().is_err());
    }

    #[test]
    fn product_flatten_signed_constants() {
        let mut output = Product::new(vec![
            Number::new_node(2.0),
            Product::new(vec![
                Symbol::new("y"),
                Negate::new(Number::new_node(3.0)),
            ]),
            Symbol::new("x"),
        ]);
        let expected = Product::new(vec![
            Negate::new(Number::new_node(6.0)),
            Symbol::new("x"),
            Symbol::new("y"),
        ]);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_numeric_negative() {
        let mut output = Product::new(vec![
            Number::new_node(2.0),
            Negate::new(Number::new_node(3.0)),
        ]);
        let expected = Negate::new(Number::new_node(6.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_negative_zero() {
        let mut output = Product::new(vec![
            Negate::new(Number::new_node(2.0)),
            Number::new_node(0.0),
        ]);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
        let number = <&Number>::try_from(&output).unwrap();
        assert_eq!(number.value.to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn product_preserve_nested_domain() {
        let mut output = Product::new(vec![
            Number::new_node(0.0),
            Sum::new(vec![
                Symbol::new("x"),
                Division::new(Number::new_node(1.0), Symbol::new("y")),
            ]),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_division_bases() {
        let base = Division::new(Number::new_node(1.0), Symbol::new("x"));
        let mut output = Product::new(vec![base.clone(), base.clone()]);
        let expected = Power::new(base, Number::new_node(2.0));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_preserve_distinct_sum_bases() {
        let mut output = Product::new(vec![
            Power::new(
                Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
                Number::new_node(2.0),
            ),
            Power::new(
                Sum::new(vec![Symbol::new("x"), Symbol::new("z")]),
                Number::new_node(2.0),
            ),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_combine_exponents_at_safe_limit() {
        let mut output = Product::new(vec![
            Power::new(
                Symbol::new("x"),
                Number::new_node(9_007_199_254_740_990.0),
            ),
            Symbol::new("x"),
        ]);
        let expected = Power::new(
            Symbol::new("x"),
            Number::new_node(9_007_199_254_740_991.0),
        );

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn product_preserve_mixed_factor_order() {
        let mut output = Product::new(vec![
            Symbol::new("z"),
            Sum::new(vec![Symbol::new("x"), Symbol::new("y")]),
            Symbol::new("a"),
        ]);
        let expected = output.clone();

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }
}
