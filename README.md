# Retold

The classic Pokémon games, rebuilt as a real iPhone app. Not an emulator: Retold's own engine
reads maps, pictures, dialogue and data from your own cartridge file. The current audio
is original to Retold, not a recording or a recreation of a cartridge soundtrack.

Planned: Red, Blue, Yellow, Gold, Silver, Crystal, FireRed, LeafGreen, Ruby, Sapphire and
Emerald. Only the official US English cartridges are accepted.

Retold ships no game data. You need your own legally obtained cartridge file.

Thanks to the [pret](https://github.com/pret) community, whose disassemblies document how the
original games work.

See [LICENSE](LICENSE). Pokémon is © Nintendo, Creatures Inc. and GAME FREAK inc. Retold is not
affiliated with them.

## Local rule and palette mods

Settings → Mods accepts one version 1 JSON file at a time, up to 8 KiB. Disable it to
restore the normal settings. A mod changes the session options, not your cartridge.
For example:

```json
{"version":1,"name":"Lake","palette":["#effeed","#83eacc","#327cab","#052849"],"voxel":true,"tilt":38,"zoom":125}
```

Only `version` and `name` are required. Optional keys are `palette` (four #RRGGBB
colors from light to dark), `walk` and `run` (1–8), `encounters` (0–200 percent),
`keepFunds` (boolean), `skin` (0–60), `voxel` (boolean), `tilt` (0–60 degrees), and
`zoom` (75–200 percent). Scripts and unknown keys are rejected.
