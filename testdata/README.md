# Sample projects

One invented project per released version of Burin (never a real job): a circle cut round, a
rectangle pocketed and a text. The test `every_sample_project_of_a_released_version_still_opens`
(src/ui/app_tests.rs) opens each one, so a change that would stop old projects from opening fails.

At each release, add that version's file:

```sh
BURIN_WRITE_SAMPLE=1 cargo test --release write_the_sample -- --ignored
```

`project-0.15.1.burin` is written the way Burin wrote projects up to 0.15.1, before files said
their format number. Files from older versions aren't here.
