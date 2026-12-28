<!-- What makes a check worth running. From the guide about checks that agents read,
  `crates/flab-core/src/definition_guide/checks.md`, and `docs/factories.md`. -->
<aside class="advice" aria-label="Good checks">
  <h4>Good checks</h4>
  <ul>
    <li>The commands that your CI runs too, so what passes here passes there.</li>
    <li>Fast ones: minutes, not hours. They end by themselves, with no watch mode and no questions.</li>
    <li>The exit code decides: 0 passes, anything else fails.</li>
    <li>They work from a fresh clone, without files that Git ignores, such as installed packages.</li>
    <li>A few, with plain names such as <code>test</code> and <code>lint</code>, the same in each product, because factories ask for them by name.</li>
  </ul>
</aside>
