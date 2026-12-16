# Sample projects

One invented project per released version of Burin (never a real job): a circle cut round, a
rectangle pocketed and a text. The test `every_sample_project_of_a_released_version_still_opens`
(src/ui/app_tests/file_format.rs) opens each one, so a change that would stop old projects from opening fails.

At each release, add that version's file:

```sh
BURIN_WRITE_SAMPLE=1 cargo test --release write_the_sample -- --ignored
```

`project-0.15.1.burin` is written the way Burin wrote projects up to 0.15.1, before files said
their format number. Files from older versions aren't here.

`every-field.json` is a project with something in every field, whatever the fields are worth together.
The test beside `Doc` reads it and writes it again, and the two texts must be the same: so a change of
structure that renames a field, changes the order of them or loses one fails. A new field goes in it.
