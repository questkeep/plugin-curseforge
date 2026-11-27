# Third-party notices

This plugin started from the [Questkeep plugin template](https://github.com/questkeep/plugin-template)
(MIT). The packaging and release tooling (`scripts/`, the workflows, `docs/RELEASING.md`) comes from
the template and the BSManager plugin (<https://github.com/questkeep/plugin-bsmanager>), and the
way the store finds a launcher follows the Prism Launcher plugin
(<https://github.com/questkeep/plugin-prism>); all of it is MIT-licensed material from the Questkeep
project (<https://github.com/questkeep/questkeep>), reused with its license.
`questkeep-plugin-sdk` is a dependency (fetched from the Questkeep repository at build time, not
copied).

The plugin reads files the CurseForge app writes; it contains no code of the app. The built-in list
of modpack category names (`src/instances.rs`) repeats the names CurseForge shows. `icon.svg` and
`store-icon.svg` are drawn for this plugin and are not CurseForge's logo. CurseForge is a trademark
of Overwolf Ltd.; this plugin is not affiliated with or endorsed by CurseForge or Overwolf.
