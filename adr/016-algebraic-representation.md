# Canonical representation of algebraic expressions and equations

## Context

Arithmico requires algebraic transformations for symbolic computation,
equation solving, and future CAS functionality.

Currently, algebraically equivalent expressions and equations can have
different structural representations in the `Node` AST. Consequently,
consumers such as `lsolve` must implement their own algebraic normalization
and coefficient extraction logic.

The `algebra` crate already provides foundational functionality through
`PartialEvaluate`, `IsBound`, and `ExpandNode`. However, a common canonical
representation of algebraic expressions and equations has not yet been
defined.

## Requirements

The canonical representation should satisfy the following requirements:

* Reuse the existing `Node` infrastructure.
* Provide deterministic representations of polynomial expressions and equations.
* Support both univariate and multivariate polynomials.
* Enable structural comparison and collection of like terms.
* Preserve mathematical semantics, domains, and solution sets.
* Preserve numerical accuracy within the limitations of floating-point arithmetic.
* Provide deterministic, terminating, and idempotent transformations.
* Remain independent of specific consumers such as `lsolve`.

Structural equivalence should be independent of `Trace` metadata.

## Decision

Algebraic expressions and equations are canonicalized using the existing
`Node` representation rather than introducing a separate symbolic AST.

Polynomial expressions are represented in expanded form, with normalized
coefficients, factors, and terms.

### Numbers and symbols

* Bound symbols and constant subexpressions are evaluated using
  `PartialEvaluate` and `IsBound`.
* Unbound symbols remain unchanged.
* Negative zero is normalized to zero.
* Non-finite values must not be silently treated as valid polynomial coefficients.
* Numerical coefficients are not rounded to zero using implicit tolerances.

### Negations

Negations are normalized to multiplication by `-1`.

```text
-x        → (-1)*x
-(-x)     → x
-(x + y)  → (-1)*x + (-1)*y
```

Canonical polynomial expressions therefore do not contain `Negate` nodes.

### Products

* Nested products are flattened.
* Numerical factors are combined into a single coefficient.
* The numerical coefficient is placed first.
* Multiplicative identities are removed.
* Symbolic factors are ordered deterministically with respect to graded reverse lexicographic order (`degrevlex`).
* Repeated polynomial factors are represented using powers.

```text
x*2*3       → 6*x
x*1         → x
(-2)*(-3)*x → 6*x
y*x         → x*y
x*x         → x^2
x^2*x^3     → x^5
```

### Sums

* Nested sums are flattened.
* Numerical summands are combined.
* Additive identities are removed.
* Like terms are collected.
* Terms are ordered according to the defined monomial ordering.
* The constant term is placed last.

```text
x + (y + z)   → x + y + z
x + 2 + 3     → x + 5
x + x         → 2*x
2*x + 3*x     → 5*x
x + y - x     → y
2*x*y + 3*y*x → 5*x*y
```

### Divisions

Divisions by finite, non-zero numerical constants may be normalized to
multiplication by their reciprocal, subject to numerical accuracy
requirements.

```text
x/2       → 0.5*x
(x + y)/2 → 0.5*x + 0.5*y
```

Divisions with symbolic denominators remain represented as `Division`
nodes unless an equivalent transformation preserving the mathematical
domain can be established.

For example, `x/x` must not be unconditionally simplified to `1`.

### Powers

* Powers with exponent `1` are replaced by their base.
* Repeated polynomial factors are combined by adding their exponents.
* Polynomial powers with non-negative integer exponents are expanded
  where mathematically valid.
* Polynomial powers with negative integer exponents are converted into division representation.
* Transformations must preserve mathematical domains.

```text
x^1       → x
x*x       → x^2
x^2*x^3   → x^5
x^(-1)    → 1/x
x^(-5)    → 1/x^5
(x + 1)^2 → x^2 + 2*x + 1
```

Non-polynomial powers remain represented as `Power` nodes.

### Distributive expansion

Products over sums are expanded using the distributive law.

```text
2*(x + y) → 2*x + 2*y
(x + y)*z → x*z + y*z
```

The existing `ExpandNode` infrastructure should be extended for this
purpose.

### Monomial ordering

Multivariate polynomials use graded reverse lexicographic ordering
(`degrevlex`).

Variables are ordered lexicographically by their names, with precedence
such as `x > y > z`.

Monomials are ordered according to the following rules:

* Monomials with a higher total degree precede monomials with a lower
  total degree.
* For monomials of equal total degree, exponent vectors are compared
  starting with the last variable.
* At the last differing exponent, the monomial with the smaller
  exponent precedes the other monomial.

For the variable precedence `x > y > z`, the resulting order is:

```text
x^2 > x*y > y^2 > x*z > y*z > z^2 > x > y > z > 1
```

For univariate polynomials, this reduces to descending exponent order.

Non-polynomial expressions require a separate deterministic structural
ordering.

### Structural equivalence

Structural equivalence is determined independently of `Trace` metadata.

Terms with the same normalized symbolic factors and exponents are
considered like terms, allowing their numerical coefficients to be
combined.

```text
2*x*y + 3*y*x → 5*x*y
```

### Equation normalization

Polynomial equations represented by `Equals` are normalized in addition
to individual algebraic expressions.

The standard normalized equation consists of all non-constant polynomial
terms on the left-hand side and a single numerical constant on the
right-hand side.

* Both sides are canonicalized.
* Non-constant terms are moved to the left-hand side.
* Constant terms are moved to the right-hand side.
* Like terms are collected across both sides.
* Polynomial terms are ordered according to `degrevlex`.
* The right-hand side is represented by a `Number` node.
* Mathematical domains and solution sets are preserved.
* Equations are not implicitly scaled.

```text
2*x + 3 = y + 5
→ 2*x - y = 2

3*(x + y) = 2*x + 4
→ x + 3*y = 4

x^2 + 3 = y^2 - 2
→ x^2 - y^2 = -5

x*y + x = 2*x*y + 3
→ (-1)*x*y + x = 3

x - x = 0
→ 0 = 0

x - x = 1
→ 0 = 1
```

Negative terms in these examples are represented internally using
normalized numerical coefficients rather than `Negate` nodes.

An alternative zero-right-hand-side representation should be supported
as an explicit transformation for future CAS functionality, such as
polynomial equation solving, Gröbner basis computation, and symbolic
root finding.

```text
2*x - y = 2
→ 2*x - y - 2 = 0
```

The constant-right-hand-side representation remains the standard form.

Unknown variables must be identified before normalization can eliminate
terms containing them.

### Canonicalization

Canonicalization combines the required algebraic transformations to
produce the defined canonical representation.

The existing `PartialEvaluate`, `IsBound`, and `ExpandNode`
infrastructure should be reused and extended where appropriate.

Canonicalization must be deterministic, terminating, and idempotent.
Expansion and factorization must remain separate operations to avoid
conflicting transformation rules.

These guarantees apply within the supported algebraic domain and the
limitations of floating-point arithmetic.

### Linear equations

Canonical linear equations are a subset of canonical polynomial
equations.

Their left-hand side consists exclusively of:

* individual symbols,
* products of a numerical coefficient and an individual symbol,
* sums of these terms,
* zero, if all symbolic terms cancel.

Their right-hand side consists of a numerical constant.

```text
3*(x + 2*y) - x + 4 = 7
→ 2*x + 6*y = 3
```

This representation allows `lsolve` to validate linearity and extract
coefficients and constants directly without performing additional
algebraic transformations.

## Alternative Considerations

### Introduce a separate symbolic AST

A dedicated symbolic representation could enforce algebraic invariants
through its type system.

However, this would introduce additional conversion logic and duplicate
parts of the existing `Node` infrastructure.

### Use lexicographic or graded lexicographic ordering

Lexicographic (`lex`) and graded lexicographic (`deglex`) ordering are
established alternatives for multivariate polynomials.

Graded reverse lexicographic ordering (`degrevlex`) is chosen because
it provides a total-degree-based ordering commonly used in computational
algebra and is suitable for future polynomial algorithms.

### Preserve negations as separate nodes

Keeping `Negate` nodes would preserve a representation closer to the
original input.

Normalization to multiplication by `-1` provides a uniform
representation of numerical coefficients and simplifies term collection
and coefficient extraction.

### Canonicalize both sides of equations independently

Canonicalizing both sides independently would preserve the original
equation structure but would prevent the collection of like terms
across both sides.

Consumers such as `lsolve` would still need to combine coefficients
and constants from both sides.

### Use a zero-right-hand-side representation by default

Representing polynomial equations in the form `p(x) = 0` is suitable
for various symbolic algorithms.

However, a constant-right-hand-side representation allows direct
extraction of coefficient matrices and constant vectors for linear
equation systems.

The zero-right-hand-side representation is therefore reserved as an
explicit transformation for future CAS functionality.

### Canonicalize expressions within individual consumers

Functions such as `lsolve` could continue implementing their own
algebraic normalization logic.

This would duplicate algebraic transformations and potentially introduce
inconsistent behavior between symbolic functions.

## Consequences

The `algebra` crate becomes responsible for algebraic normalization,
expansion, term collection, equation normalization, and canonicalization.

Consumers such as `lsolve` operate on canonicalized expressions and
equations and remain responsible for their specific mathematical tasks.

### Positive

* Consistent representation of polynomial expressions and equations.
* Deterministic ordering of terms and factors.
* Simplified structural comparison and collection of like terms.
* Direct extraction of coefficient matrices and constant vectors.
* Reduced complexity of `lsolve`.
* Reusable infrastructure for future symbolic algebra and CAS functionality.
* Compatibility with future multivariate polynomial algorithms.

### Negative

* Additional algebraic transformations and structural comparison
  mechanisms must be implemented.
* Canonicalization introduces additional computational overhead.
* Distributive expansion may significantly increase expression size.
* Floating-point limitations complicate numerical equivalence and
  coefficient normalization.
* Preservation of mathematical domains and solution sets requires
  careful consideration when defining transformation rules.