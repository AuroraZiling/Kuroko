---
id: ch02_dusk
title: Dusk on Lantern Hill
chapter: 2
---

## start | The Hill at Dusk

@bg hill "The hill at dusk, one lamp over the post office door, the town's lights far below" transition=dissolve(1.2s) wait
@bgm parting fade=1.5s volume=0.8 loop_start=18.1818 loop_end=32.7273
@bgs air wind volume=0.6 fade=1s
@se chime

Outside, the wind has the hill to itself.

@show haru/normal at=left enter=fade(0.4s)
@show rin/normal at=right enter=fade(0.4s)

**Haru** (normal): That's the lock done. The lamp has a little oil left. I never could turn it off early.

**Haru** (laugh): Goodnight, {{player.name}}. Goodnight, boss.

@hide haru exit=slide_left(0.6s)
@show rin/sad at=center

@if read_letter
**Rin** (shy): "Leave the lamp on for as long as you can stand to."
@else
**Rin** (sad): I keep thinking about the envelope. What if it said something nice?
@endif

**Rin** (sad): The last train is at seven. {w=0.4}After that there isn't one until morning.

@choice
- Stay until the lamp goes out [disabled_if: affection.rin < 2, hint: "She isn't sure you mean it"] -> @set affection.rin += 1; @jump #lamp
- Walk her to the last train -> @jump #train

## lamp | Until It Goes Out

@show rin/surprised

**Rin** (surprised): You'd miss it on purpose?

**Rin** (shy): {speed=0.6}...I was going to ask you.{/speed} {w=0.4}I was going to ask you since {size=1.2}July.{/size}

@hide rin exit=fade(0.5s)
@cg lamp_window "Two people on the post office steps under one warm lamp, the letter open between them, the town below" transition=fade_white(1.4s) wait
@se chime

The lamp burns for another two hours and eleven minutes. Neither of you looks at the time.

@fx flash intensity=0.5 duration=0.6s

When it goes out there are more stars than either of you expected.

**Rin** (smile): Look.

@set persistent.evenings += 1
@stop bgs fade=3s
@ending lamp "The Lamp Stays Lit"

## train | The Seven O'Clock

@bg platform "Country railway platform at night, a single carriage with its windows lit, light rain" transition=wipe_left(0.9s) wait
@fx rain intensity=0.6 duration=1s
@show rin/normal at=center enter=fade(0.4s)

**Rin** (normal): You didn't have to walk me all the way.

@if read_letter
**Rin** (smile): Here. You keep the letter. {w=0.3}Then I have to come back for it.
@else
**Rin** (smile): When that bag gets to wherever it goes, {w=0.3}somebody's going to have a very strange morning.
@endif

@hide rin exit=slide_right(0.8s) wait
@cg last_train "The last carriage pulling away, one hand raised against a lit window" transition=blinds(1s) wait
@se chime

The carriage shrinks to one lit window, then to a star, then to the place where a star was.

Up on the hill, somebody has left the lamp on.

@set persistent.evenings += 1
@fx rain duration=1.5s clear
@stop bgs fade=3s
@ending train "The Last Train Down"
