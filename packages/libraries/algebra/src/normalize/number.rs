use evaluator::Error;
use node::{Node, Number};

use crate::normalize::NormalizeNode;

impl NormalizeNode for Number {
    fn normalize_node(node: &mut Node) -> Result<(), Error> {
        let Node::Number(number) = node else {
            return Err(Error::unreachable());
        };

        // normalizes -0.0 to 0.0
        if number.value == 0.0 && number.value.is_sign_negative() {
            number.value = 0.0;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use node::Number;

    use crate::Normalize;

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
}
