# Contributing to SRA Engine

Thank you for your interest in contributing to the SRA Engine project! This document provides guidelines and instructions for contributing.

---

## 📋 Table of Contents

- [Code of Conduct](#code-of-conduct)
- [Getting Started](#getting-started)
- [Development Setup](#development-setup)
- [How to Contribute](#how-to-contribute)
- [Coding Standards](#coding-standards)
- [Testing Requirements](#testing-requirements)
- [Pull Request Process](#pull-request-process)
- [Documentation](#documentation)
- [Community](#community)

---

## 📜 Code of Conduct

### Our Pledge

We are committed to providing a welcoming and inspiring community for all. Please be respectful and constructive in your interactions.

### Expected Behavior

- ✅ Be respectful and inclusive
- ✅ Use welcoming and professional language
- ✅ Accept constructive criticism gracefully
- ✅ Focus on what is best for the community
- ✅ Show empathy towards other community members

### Unacceptable Behavior

- ❌ Harassment or discriminatory language
- ❌ Trolling or insulting comments
- ❌ Personal or political attacks
- ❌ Publishing others' private information
- ❌ Other conduct inappropriate in a professional setting

---

## 🚀 Getting Started

### Prerequisites

- **Rust**: 1.75 or higher
- **Git**: Latest version
- **Cargo**: Comes with Rust
- **Docker** (optional): For containerized development

### Fork and Clone

1. Fork the repository on GitHub
2. Clone your fork locally:
   ```bash
   git clone https://github.com/YOUR_USERNAME/sra-engine.git
   cd sra-engine
   ```
3. Add upstream remote:
   ```bash
   git remote add upstream https://github.com/ORIGINAL_OWNER/sra-engine.git
   ```

---

## 💻 Development Setup

### 1. Install Dependencies

```bash
# Update Rust
rustup update

# Install development tools
cargo install cargo-watch
cargo install cargo-audit
cargo install cargo-tarpaulin  # For coverage
```

### 2. Build the Project

```bash
# Debug build
cargo build

# Release build
cargo build --release

# Build with all features
cargo build --release --features full
```

### 3. Run Tests

```bash
# Run all tests
cargo test --all

# Run specific test suite
cargo test --lib
cargo test --test integration_tests

# Run with output
cargo test -- --nocapture
```

### 4. Run Benchmarks

```bash
# Run all benchmarks
cargo bench

# Run specific benchmark
cargo bench --bench engine_bench
```

---

## 🤝 How to Contribute

### Types of Contributions

We welcome various types of contributions:

1. **🐛 Bug Reports**: Report issues you encounter
2. **✨ Feature Requests**: Suggest new features or improvements
3. **📝 Documentation**: Improve or add documentation
4. **🔧 Code**: Fix bugs or implement features
5. **🧪 Tests**: Add or improve test coverage
6. **🎨 Design**: UI/UX improvements for APIs or tools
7. **📊 Research**: Algorithm improvements or optimizations

### Reporting Bugs

**Before submitting a bug report:**
- Check existing issues to avoid duplicates
- Verify the bug exists in the latest version
- Collect relevant information (version, OS, logs)

**Bug report should include:**
- Clear, descriptive title
- Steps to reproduce the issue
- Expected vs. actual behavior
- Environment details (OS, Rust version, etc.)
- Code samples or error messages
- Possible solution (if you have one)

**Template:**
```markdown
## Bug Description
[Clear description of the bug]

## Steps to Reproduce
1. Step one
2. Step two
3. Step three

## Expected Behavior
[What should happen]

## Actual Behavior
[What actually happens]

## Environment
- OS: [e.g., Ubuntu 22.04]
- Rust version: [e.g., 1.75.0]
- SRA Engine version: [e.g., 0.2.0]

## Additional Context
[Any other relevant information]
```

### Suggesting Features

**Before submitting a feature request:**
- Check if the feature already exists
- Review planned features in CHANGELOG.md
- Consider if it aligns with project goals

**Feature request should include:**
- Clear, descriptive title
- Problem statement (what need does this address?)
- Proposed solution
- Alternative solutions considered
- Impact on existing functionality
- Willingness to implement (if applicable)

---

## 💎 Coding Standards

### Rust Style Guide

Follow the [Rust Style Guide](https://doc.rust-lang.org/1.0.0/style/) and use `rustfmt`:

```bash
# Format code
cargo fmt

# Check formatting without changes
cargo fmt -- --check
```

### Code Quality

Run clippy before submitting:

```bash
# Run clippy
cargo clippy --all-targets --all-features

# Fail on warnings
cargo clippy --all-targets --all-features -- -D warnings
```

### Best Practices

1. **Naming Conventions**
   - Use `snake_case` for functions and variables
   - Use `CamelCase` for types and traits
   - Use `SCREAMING_SNAKE_CASE` for constants
   - Use descriptive names that convey intent

2. **Error Handling**
   - Use `Result<T, E>` for recoverable errors
   - Use custom error types from `error.rs`
   - Provide meaningful error messages
   - Document error conditions in function docs

3. **Documentation**
   - Document all public APIs
   - Include examples in doc comments
   - Use `///` for item documentation
   - Use `//!` for module documentation
   - Document panics, errors, and safety concerns

4. **Code Organization**
   - Keep functions focused and small
   - Use modules to organize related functionality
   - Limit file size to ~500 lines when possible
   - Extract complex logic into helper functions

5. **Performance**
   - Profile before optimizing
   - Use `#[inline]` judiciously
   - Prefer iterators over loops when appropriate
   - Avoid unnecessary allocations

6. **Safety**
   - Minimize use of `unsafe`
   - Document all `unsafe` blocks with safety invariants
   - Prefer safe abstractions when possible

### Example Code Style

```rust
/// Computes the water recommendation using the SRA algorithm.
///
/// # Arguments
///
/// * `reading` - Current soil sensor reading
/// * `step` - Current time step in the simulation
///
/// # Returns
///
/// Water recommendation in liters per square meter
///
/// # Examples
///
/// ```
/// use sra_engine::{SRAEngine, SoilReading, SoilType};
///
/// let mut engine = SRAEngine::new();
/// let reading = SoilReading {
///     salinity: 1.5,
///     n: 50.0,
///     p: 30.0,
///     k: 40.0,
///     soil_type: SoilType::Loamy,
///     temperature: 25.0,
///     humidity: 60.0,
///     moisture: 45.0,
/// };
///
/// let water = engine.compute_water_needed(&reading, 0);
/// assert!(water > 0.0);
/// ```
pub fn compute_water_needed(&mut self, reading: &SoilReading, step: usize) -> f32 {
    // Implementation
}
```

---

## 🧪 Testing Requirements

### Test Coverage

- All new features must include tests
- Bug fixes must include regression tests
- Aim for >80% code coverage
- Test edge cases and error conditions

### Test Types

1. **Unit Tests** (`#[cfg(test)]` in source files)
   ```rust
   #[cfg(test)]
   mod tests {
       use super::*;

       #[test]
       fn test_feature() {
           // Test implementation
       }
   }
   ```

2. **Integration Tests** (`tests/` directory)
   ```rust
   // tests/my_integration_test.rs
   use sra_engine::*;

   #[test]
   fn test_integration() {
       // Integration test
   }
   ```

3. **Documentation Tests** (in doc comments)
   ```rust
   /// # Examples
   /// ```
   /// assert_eq!(2 + 2, 4);
   /// ```
   ```

### Running Tests

```bash
# All tests
cargo test --all

# Specific test
cargo test test_name

# With logging
RUST_LOG=debug cargo test

# Coverage report
cargo tarpaulin --all-features --workspace --timeout 120 --out Html
```

---

## 📥 Pull Request Process

### Before Submitting

1. **Update your fork**:
   ```bash
   git fetch upstream
   git rebase upstream/main
   ```

2. **Create a feature branch**:
   ```bash
   git checkout -b feature/your-feature-name
   # or
   git checkout -b fix/your-bug-fix
   ```

3. **Make your changes**:
   - Write clean, documented code
   - Add tests for new functionality
   - Update documentation as needed
   - Follow coding standards

4. **Test thoroughly**:
   ```bash
   cargo test --all
   cargo clippy --all-targets --all-features
   cargo fmt -- --check
   ```

5. **Commit with clear messages**:
   ```bash
   git add .
   git commit -m "feat: add new irrigation algorithm"
   # or
   git commit -m "fix: correct moisture calculation"
   ```

### Commit Message Format

Follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Types:**
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation changes
- `style`: Code style changes (formatting)
- `refactor`: Code refactoring
- `perf`: Performance improvements
- `test`: Adding or updating tests
- `chore`: Maintenance tasks
- `ci`: CI/CD changes

**Examples:**
```
feat(ml): add transformer architecture for soil prediction

Implements multi-head attention mechanism for improved
time-series prediction of soil moisture levels.

Closes #123
```

```
fix(api): correct WebSocket authentication handling

The WebSocket server was not properly validating API keys
for certain endpoints. This commit adds proper validation
and error handling.

Fixes #456
```

### Submitting the Pull Request

1. **Push to your fork**:
   ```bash
   git push origin feature/your-feature-name
   ```

2. **Create PR on GitHub**:
   - Use a clear, descriptive title
   - Fill out the PR template completely
   - Reference related issues
   - Add screenshots/demos if applicable
   - Request review from maintainers

3. **PR Template**:
   ```markdown
   ## Description
   [Clear description of changes]

   ## Type of Change
   - [ ] Bug fix
   - [ ] New feature
   - [ ] Breaking change
   - [ ] Documentation update

   ## Testing
   - [ ] All tests pass
   - [ ] Added new tests
   - [ ] Updated documentation

   ## Checklist
   - [ ] Code follows style guidelines
   - [ ] Self-review completed
   - [ ] Comments added for complex code
   - [ ] Documentation updated
   - [ ] No new warnings
   - [ ] Added tests
   - [ ] All tests passing

   ## Related Issues
   Closes #[issue_number]
   ```

4. **Address Review Feedback**:
   - Respond to all comments
   - Make requested changes
   - Push updates to the same branch
   - Request re-review when ready

### After PR is Merged

1. **Delete your branch**:
   ```bash
   git checkout main
   git pull upstream main
   git branch -d feature/your-feature-name
   ```

2. **Celebrate!** 🎉 Thank you for contributing!

---

## 📚 Documentation

### Documentation Types

1. **Code Documentation**:
   - Doc comments (`///` and `//!`)
   - Examples in doc comments
   - Generated with `cargo doc`

2. **User Documentation**:
   - `docs/user/` - User guides
   - README.md - Project overview
   - CHANGELOG.md - Version history

3. **Technical Documentation**:
   - `docs/technical/` - Architecture, algorithms
   - Implementation notes
   - Design decisions

4. **Research Documentation**:
   - `docs/research/` - Algorithm comparisons
   - Performance benchmarks
   - Academic papers

### Writing Documentation

**Good documentation should:**
- Be clear and concise
- Include examples
- Explain the "why", not just the "what"
- Use proper formatting (Markdown)
- Include diagrams when helpful
- Be kept up-to-date with code changes

**Generate and view docs:**
```bash
cargo doc --no-deps --all-features --open
```

---

## 🌐 Community

### Communication Channels

- **GitHub Issues**: Bug reports and feature requests
- **GitHub Discussions**: General questions and discussions
- **Pull Requests**: Code contributions
- **Email**: [your-email@example.com] (for security issues)

### Getting Help

- Check existing documentation in `docs/`
- Search GitHub issues
- Ask in GitHub Discussions
- Review examples in `examples/`

### Recognition

Contributors are recognized in:
- GitHub contributors page
- Release notes (CHANGELOG.md)
- Project README (for significant contributions)

---

## 🙏 Thank You!

Your contributions make this project better. Whether it's fixing a typo, reporting a bug, or implementing a new feature, every contribution is valued and appreciated.

**Key Points to Remember:**
- ✅ Be respectful and professional
- ✅ Follow coding standards
- ✅ Write tests for your code
- ✅ Document your changes
- ✅ Communicate clearly

**Questions?** Don't hesitate to ask in GitHub Discussions or issues!

---

**License**: By contributing, you agree that your contributions will be licensed under the same license as the project (MIT License).

**Version**: 1.0  
**Last Updated**: 2024