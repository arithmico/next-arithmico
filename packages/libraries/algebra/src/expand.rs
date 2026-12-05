use evaluator::{Error, Options};
use node::Node;

use crate::{PartialEvaluate, normalize::Normalize, sealed::Sealed};

#[allow(private_bounds)]
pub trait ExpandNode: Sealed {
    fn expand(&mut self, options: Options) -> Result<(), Error>;
}

impl ExpandNode for Node {
    fn expand(&mut self, options: Options) -> Result<(), Error> {
        self.partial_evaluate(options)?;
        self.normalize()
    }
}

#[cfg(test)]
mod tests {
    use common::AngleUnit;
    use evaluator::{Api, Stack};
    use node::{Product, Sum, Symbol};

    use super::*;

    #[test]
    fn sum_flatten() {
        let api = Api::default();
        let stack = Stack::new();
        let options = Options::new(&stack, &api, AngleUnit::default());
        let mut output = Sum::new(vec![
            Sum::new(vec![Symbol::new("a"), Symbol::new("b")]),
            Symbol::new("c"),
        ]);
        output.expand(options).unwrap();
        assert_eq!(
            output,
            Sum::new(vec![
                Symbol::new("a"),
                Symbol::new("b"),
                Symbol::new("c"),
            ])
        )
    }

    #[test]
    fn product_flatten() {
        let api = Api::default();
        let stack = Stack::new();
        let options = Options::new(&stack, &api, AngleUnit::default());
        let mut output = Product::new(vec![
            Product::new(vec![Symbol::new("a"), Symbol::new("b")]),
            Symbol::new("c"),
        ]);
        output.expand(options).unwrap();
        assert_eq!(
            output,
            Product::new(vec![
                Symbol::new("a"),
                Symbol::new("b"),
                Symbol::new("c"),
            ])
        )
    }
}
