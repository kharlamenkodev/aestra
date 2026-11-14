# Elegant Objects in this Rust project

Elegant Objects is mandatory and takes precedence over Angry Tests and conventional Rust advice.
The mappings below express its rules in Rust; they are not a general permission to substitute an
idiomatic procedural design.

## Primary references

- [Elegant Objects principles](https://www.elegantobjects.org/).
- [The author's book and volume references](https://www.yegor256.com/elegant-objects.html).
- [Volume 1 chapter headings](https://www.yegor256.com/images/books/elegant-objects/contents.pdf).
- [Seven Virtues of a Good Object](https://www.yegor256.com/2014/11/20/seven-virtues-of-good-object.html).
- [Constructors Must Be Code-Free](https://www.yegor256.com/2015/05/07/ctors-must-be-code-free.html).
- [Single Statement Unit Tests](https://www.yegor256.com/2017/05/17/single-statement-unit-tests.html).

The sources remain normative. The Rust-specific decisions in this document are project policy,
not quotations or claims that the author published a Rust style guide.

## Objects and contracts

Represent identifiable domain entities with small objects and private state. Compose collaborators
behind narrow traits; public behavioral methods implement a trait contract. Prefer decoration over
implementation inheritance. Use fewer than five public behavioral methods per object; split a larger
responsibility. Encapsulate only the collaborators the object needs, and encapsulate something rather
than creating a stateless namespace.

Use entity names rather than occupational names such as Manager, Processor, Controller, or Helper.
Methods that produce an object/result use noun-based names; operations on an external resource use
verbs. Boolean queries state a proposition.

Avoid utility functions, static behavior, singleton access, public constants, and getter/setter APIs.
Keep objects immutable. Avoid nulls, runtime type inspection, casting between implementations, and
ORM/ActiveRecord domain models. Preserve substitutability through contracts.

These requirements derive from the principles, volume 1 headings, and Seven Virtues linked above.

## Rust mappings

### Traits and encapsulation

Use Rust traits for behavioral contracts. Generic trait bounds and trait objects are both valid;
choose dispatch for the actual lifetime and performance requirements. A concrete struct's public
inherent methods are limited to construction. Other public behavior belongs to trait implementations.
An inherent private helper must still act on its object, not become a static utility.

Keep domain fields private. Computed observations such as a path-loss result are behavior; exposing
stored fields so another object can implement the owner's behavior is a getter-based design.
Represent a scenario, array, propagation path, job, or observation rather than a procedural engine
namespace containing unrelated routines.

Explicit wire/configuration records may exist solely at a serialization boundary. Keep them separate
from domain objects and give them no simulation decisions. This mapping permits transport records,
not public mutable domain state or a general data-object architecture.

### Construction and evaluation

Choose one primary constructor that only binds supplied values and collaborators. Secondary
constructors delegate. In Rust, associated construction functions such as `new` supply the allocation
entry point that the language otherwise expresses with struct literals; they are not permission for
other receiver-less behavior.

Construction must not validate inputs, calculate radio results, parse files, spawn processes, contact
a server, acquire resources, or publish an object globally. Perform such work through the object's
explicit behavior, returning a result when it can fail. A renamed factory, From/Default implementation,
or builder must not conceal constructor work. Keep validation failures observable at the contracted
operation; do not replace them with fabricated successful values.

This applies to test fixture objects too. A process fixture may encapsulate arguments at construction;
launching that process happens when its behavior is invoked.

### Immutability and effects

Prefer owned immutable values and explicit collaborators. Changes to scenario data create a new
scenario value. Model a job's changing external state through a resource contract; the object can
represent the job without exposing mutable internal fields.

Do not use interior mutability, global registries, or shared mutable caches to evade this rule.
Model unavoidable OS/runtime effects in boundary objects with explicit ownership and contracts.
Local Rust borrowing syntax does not by itself determine object immutability: review whether an
object's identity/state can change observably.

### Absence, failures, and representation

Use Result for recoverable failures and preserve causes. The executable boundary reports failures;
lower layers must not swallow errors, terminate the process, or turn a failed operation into success.
Avoid unwrap/expect in production behavior. Resource ownership and Drop provide deterministic release.

Model genuine optional input with an explicit contract, such as Option at a configuration boundary;
use a meaningful collaborator for optional behavior rather than a missing dependency. Do not introduce
sentinel numbers, empty strings, or fake objects to disguise missing required values.

Match an enum's documented variants for domain choices and errors. Do not downcast trait objects or
branch on an implementation's identity. Numerical representation conversions need an explicit range,
precision, and units contract; unchecked casts are not a shortcut around it. This is a project mapping
of EO's casting rule to scientific Rust, not a ban on representing a number in another documented unit.

### Language and framework boundaries

Rust requires a main entry point, test entry functions, attributes, and the signatures of standard and
third-party traits. Keep those adapters mechanical and isolate the actual behavior in compliant
objects. Compiler attributes and derives may provide structural integration; they must not inject
hidden domain behavior. In particular, clap's generated argument representation is a boundary record,
not a model for antenna or job objects.

These necessities do not authorize new procedural domain functions, mutable objects, or utilities.
Document any proposed additional mapping and resolve the conflict before adopting it; never invent a
silent exemption in a code review.

## Test structure takes priority

A test body is one assertion expression evaluating composed fixtures/observations. Fixture behavior
owns resource acquisition and observation; keep the test declarative. The assertion must provide a
specific failure explanation and check one contracted behavior, not a bag of unrelated conditions.

Where an Angry Tests recommendation to introduce a local binding conflicts with the EO single-statement
rule, preserve the single assertion and place the named input in a composed fixture. Do not hide
an imperative test script inside an assertion block. Scientific reference fixtures remain independent
of the production calculation.

## Enforcement

Review each changed type's represented entity, encapsulated state, constructor work, public trait
surface, mutation, and error behavior. Review tests and test helpers by the same object-design rules.
Rustfmt and Clippy enforce their own checks; neither proves EO conformance. A passing build does not
waive a failed design review.
