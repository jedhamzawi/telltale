# ecs240-project

Group project for ECS240 Programming Languages at UC Davis

## Final Report

The final report is found at [report/report.pdf](report/report.pdf). The `report` directory also has the LaTeX file from which the PDF was compiled.

## Code

Telltale is a [Cargo workspace](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html) with each crate in the [crates](crates/) directory.

## Architecture

![Architecture diagram](report/architecture.png)

- `telltale-core`: AST definition
- `telltale-parser`: Lexer + Parser
- `telltale-interpreter`: Reference Interpreter
- `telltale-compiler`: Telltalte to Rust Compiler
- `telltale-cli`: CLI tool to interact with components; `run` to run the interpreter, `compile` to compile
- `telltale-analyzer` (unfinished): static analysis tool

Everything depends on the core, and the CLI depends on everything.

There's not really any canonical definition of "Language Edition/Version" right now.
The closest thing is `telltale-core` crate version, probably.

