# SemVer compatibility of API changes

Source: the Cargo Book, "SemVer Compatibility" (https://doc.rust-lang.org/cargo/reference/semver.html, MIT OR Apache-2.0). The classification below is that chapter's own list. Read the chapter for the reasoning and examples behind an entry.

For a `0.y.z` crate, a change in `y` is the major release and a change in `z` is the minor one. Cargo treats only the left-most non-zero component as incompatible, so `0.1.4 -> 0.2.0` is breaking and `0.1.4 -> 0.1.5` is not.

## Items

- Major: renaming, moving or removing any public item
- Minor: adding new public items

## Types

- Major: changing the alignment, layout or size of a well-defined type

## Structs

- Major: adding a private struct field when all current fields are public
- Major: adding a public field when no private field exists
- Minor: adding or removing private fields when at least one already exists
- Minor: going from a tuple struct with all private fields (with at least one field) to a normal struct, or the reverse

## Enums

- Major: adding new enum variants (without `non_exhaustive`)
- Major: adding new fields to an enum variant

## Traits

- Major: adding a non-defaulted trait item
- Major: any change to trait item signatures
- Possibly breaking: adding a defaulted trait item
- Major: adding a trait item that makes the trait non-object safe
- Major: adding a type parameter without a default
- Minor: adding a defaulted trait type parameter

## Implementations

- Possibly breaking: adding any inherent items

## Generics

- Major: tightening generic bounds
- Minor: loosening generic bounds
- Minor: adding defaulted type parameters
- Minor: generalizing a type to use generics (with identical types)
- Major: generalizing a type to use generics (with possibly different types)
- Minor: changing a generic type to a more generic type
- Major: capturing more generic parameters in a return-position `impl Trait`

## Functions

- Major: adding or removing function parameters
- Possibly breaking: introducing a new function type parameter
- Minor: generalizing a function to use generics (supporting the original type)
- Major: generalizing a function to use generics with a type mismatch
- Minor: making an unsafe function safe

## Attributes

- Major: switching from `no_std` support to requiring `std`
- Major: adding `non_exhaustive` to an existing enum, variant, or struct with no private fields

## Tooling and environment

- Possibly breaking: changing the minimum version of Rust required
- Possibly breaking: changing the platform and environment requirements
- Minor: introducing new lints

## Cargo

- Minor: adding a new Cargo feature
- Major: removing a Cargo feature
- Major: removing a feature from a feature list if that changes functionality or public items
- Possibly breaking: removing an optional dependency
- Minor: changing dependency features
- Minor: adding dependencies
