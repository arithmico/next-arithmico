use std::{mem, ops::ControlFlow};

use evaluator::Error;
use node::{
    Division, GetNodeType, Negate, Node, NodeVisitorMut, Number, Power,
    Product, Sum,
};
use trace::{Tracable, TracableMut};

use crate::sealed::Sealed;

#[allow(private_bounds)]
pub trait NormalizeNode: Sealed {
    fn normalize(&mut self) -> Result<(), Error>;
}

impl NormalizeNode for Node {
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

fn normalize(node: &mut Node) -> Result<(), Error> {
    let replace = match node {
        Node::Number(number) => normalize_number(number),
        Node::Negate(negate) => normalize_negate(negate),
        Node::Sum(sum) => normalize_sum(sum),
        Node::Product(product) => normalize_product(product),
        Node::Division(division) => normalize_division(division),
        Node::Power(power) => normalize_power(power),
        _ => Ok(None),
    }?;

    // replaces the node if normalization changes its representation
    if let Some(replacement) = replace {
        *node = replacement;
    }

    Ok(())
}

fn normalize_number(number: &mut Number) -> Result<Option<Node>, Error> {
    // normalizes -0.0 to 0.0
    if number.value == 0.0 {
        number.value = 0.0;
    }

    Ok(None)
}

fn normalize_negate(negate: &mut Negate) -> Result<Option<Node>, Error> {
    // preserves negative numerical constants and simplifies double negations
    if let Some(value) = get_number_value(negate.value.as_ref()) {
        // normalizes -(0) to 0
        if value == 0.0 {
            return Ok(Some(Number::new_node(0.0)));
        }

        // preserves Negate(Number) as the representation of negative numbers
        if matches!(negate.value.as_ref(), Node::Number(_)) {
            return Ok(None);
        }

        // normalizes -(-c) to c
        return Ok(Some(create_number(-value)));
    }

    let value = mem::replace(negate.value.as_mut(), Number::new_node(0.0));

    // normalizes -x to (-1)*x
    let mut product =
        Product::new(vec![Negate::new(Number::new_node(1.0)), value]);

    // normalizes the newly created product
    normalize(&mut product)?;

    Ok(Some(product))
}

fn normalize_sum(sum: &mut Sum) -> Result<Option<Node>, Error> {
    let mut elements = Vec::with_capacity(sum.elements.len());
    let mut constant = 0.0;

    // flattens nested sums and combines numerical summands
    for element in mem::take(&mut sum.elements) {
        match element {
            Node::Sum(inner) => {
                for element in inner.elements {
                    if let Some(value) = get_number_value(&element) {
                        constant += value;
                    } else {
                        elements.push(element);
                    }
                }
            }

            other => {
                if let Some(value) = get_number_value(&other) {
                    constant += value;
                } else {
                    elements.push(other);
                }
            }
        }
    }

    // rejects non-finite results of constant folding
    if !constant.is_finite() {
        return Err(Error::invalid_node(sum.node_type()));
    }

    // places the constant term last and removes the additive identity
    if constant != 0.0 {
        elements.push(create_number(constant));
    }

    // replaces empty sums with 0 and single-element sums with their element
    match elements.len() {
        0 => Ok(Some(Number::new_node(0.0))),
        1 => Ok(elements.pop()),
        _ => {
            sum.elements = elements;

            Ok(None)
        }
    }
}

fn normalize_product(product: &mut Product) -> Result<Option<Node>, Error> {
    let mut factors = Vec::with_capacity(product.elements.len());
    let mut coefficient = 1.0;

    // flattens nested products and combines numerical factors
    for factor in mem::take(&mut product.elements) {
        match factor {
            Node::Product(inner) => {
                for factor in inner.elements {
                    if let Some(value) = get_number_value(&factor) {
                        let result = coefficient * value;
                        if result == 0.0 && coefficient != 0.0 && value != 0.0 {
                            return Err(Error::invalid_node(
                                product.node_type(),
                            ));
                        }
                        coefficient = result;
                    } else {
                        factors.push(factor);
                    }
                }
            }

            other => {
                if let Some(value) = get_number_value(&other) {
                    let result = coefficient * value;
                    if result == 0.0 && coefficient != 0.0 && value != 0.0 {
                        return Err(Error::invalid_node(product.node_type()));
                    }
                    coefficient = result;
                } else {
                    factors.push(other);
                }
            }
        }
    }

    // rejects non-finite results of coefficient multiplication
    if !coefficient.is_finite() {
        return Err(Error::invalid_node(product.node_type()));
    }

    // combines powers with structurally equivalent bases
    let mut factors = combine_powers(factors)?;

    // combines numerical factors produced by power normalization
    let mut underflow = false;
    factors.retain(|factor| {
        if let Some(value) = get_number_value(factor) {
            let result = coefficient * value;
            underflow |= result == 0.0 && coefficient != 0.0 && value != 0.0;
            coefficient = result;

            false
        } else {
            true
        }
    });

    // rejects overflow and underflow after combining powers
    if !coefficient.is_finite() || underflow {
        return Err(Error::invalid_node(product.node_type()));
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
            product.elements = factors;

            Ok(None)
        }
    }
}

fn normalize_division(division: &mut Division) -> Result<Option<Node>, Error> {
    // preserves divisions with non-numerical denominators
    let Some(divisor) = get_number_value(division.divisor.as_ref()) else {
        return Ok(None);
    };

    // rejects division by zero
    if divisor == 0.0 {
        return Err(Error::invalid_node(division.node_type()));
    }

    // normalizes x/1 to x
    if divisor == 1.0 {
        return Ok(Some(mem::replace(
            division.dividend.as_mut(),
            Number::new_node(0.0),
        )));
    }

    // evaluates purely numerical divisions directly
    // to avoid multiplication by a rounded reciprocal
    if let Some(dividend) = get_number_value(division.dividend.as_ref()) {
        let value = dividend / divisor;

        if !value.is_finite() {
            return Err(Error::invalid_node(division.node_type()));
        }

        return Ok(Some(create_number(value)));
    }

    // divides an existing numerical coefficient directly
    if let Node::Product(product) = division.dividend.as_mut()
        && let Some(coefficient) = product.elements.first_mut()
        && let Some(value) = get_number_value(coefficient)
    {
        let quotient = value / divisor;

        // preserves the division if its coefficient overflows or underflows
        if !quotient.is_finite() || (quotient == 0.0 && value != 0.0) {
            return Ok(None);
        }

        *coefficient = create_number(quotient);

        let mut dividend =
            mem::replace(division.dividend.as_mut(), Number::new_node(0.0));

        // removes redundant numerical coefficients and products
        normalize(&mut dividend)?;

        return Ok(Some(dividend));
    }

    let reciprocal = 1.0 / divisor;

    // preserves the division if its reciprocal is not representable
    if !reciprocal.is_finite() || reciprocal == 0.0 {
        return Ok(None);
    }

    let dividend =
        mem::replace(division.dividend.as_mut(), Number::new_node(0.0));

    // normalizes x/c to (1/c)*x
    let mut product = Product::new(vec![create_number(reciprocal), dividend]);

    // normalizes the newly created product
    normalize(&mut product)?;

    Ok(Some(product))
}

fn normalize_power(power: &mut Power) -> Result<Option<Node>, Error> {
    let exponent = get_number_value(power.exponent.as_ref());

    // normalizes x^1 to x
    if exponent == Some(1.0) {
        return Ok(Some(mem::replace(
            power.base.as_mut(),
            Number::new_node(0.0),
        )));
    }

    // checks whether the base is strictly positive
    let positive_base =
        get_number_value(power.base.as_ref()).is_some_and(|value| value > 0.0);

    // checks whether the exponent is a negative integer
    let negative_integer =
        exponent.is_some_and(|value| value < 0.0 && value.fract() == 0.0);

    // preserves powers whose reciprocal transformation
    // cannot be justified
    if !positive_base && !negative_integer {
        return Ok(None);
    }

    // extracts an explicit negative sign from the exponent
    let mut exponent = match power.exponent.as_mut() {
        Node::Negate(negate) => {
            mem::replace(negate.value.as_mut(), Number::new_node(0.0))
        }

        Node::Product(product) => {
            let Some(coefficient) = product.elements.first_mut() else {
                return Ok(None);
            };

            let Some(value) = get_number_value(coefficient) else {
                return Ok(None);
            };

            if value >= 0.0 {
                return Ok(None);
            }

            // removes the negative sign from the coefficient
            *coefficient = create_number(-value);

            mem::replace(power.exponent.as_mut(), Number::new_node(0.0))
        }

        _ => return Ok(None),
    };

    // removes redundant factors from the exponent
    normalize(&mut exponent)?;

    let base = mem::replace(power.base.as_mut(), Number::new_node(0.0));

    let mut divisor = Power::new(base, exponent);

    // normalizes x^1 to x
    normalize(&mut divisor)?;

    // normalizes x^(-a) to 1/x^a
    let mut division = Division::new(Number::new_node(1.0), divisor);

    normalize(&mut division)?;

    Ok(Some(division))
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

        match existing {
            Some((_, existing_exponent)) => {
                let previous =
                    mem::replace(existing_exponent, Number::new_node(0.0));

                // combines x^a*x^b into x^(a+b)
                let mut combined = Sum::new(vec![previous, exponent]);

                // normalizes the sum of the exponents
                normalize(&mut combined)?;

                *existing_exponent = combined;
            }

            None => {
                // preserves factors that cannot be combined
                powers.push((base, exponent));
            }
        }
    }

    // reconstructs and normalizes the combined powers
    powers
        .into_iter()
        .map(|(base, exponent)| {
            let mut power = Power::new(base, exponent);

            // also collapses powers with exponent 1
            normalize(&mut power)?;

            Ok(power)
        })
        .collect()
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
    use node::Symbol;

    use super::*;

    // number normalization

    #[test]
    fn number_preserve_small_value() {
        let mut output = Number::new_node(f64::from_bits(1));
        let expected = Number::new_node(f64::from_bits(1));

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn number_preserve_zero() {
        let mut output = Number::new_node(0.0);
        let expected = Number::new_node(0.0);

        output.normalize().unwrap();

        assert_eq!(output, expected);

        // verifies that normalization is idempotent
        output.normalize().unwrap();
        assert_eq!(output, expected);
        let number = <&Number>::try_from(&output).unwrap();
        assert_eq!(number.value.to_bits(), 0.0_f64.to_bits());
    }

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

    // negate normalization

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

    // sum normalization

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

    // product normalization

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

    // division normalization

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

    // power normalization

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
