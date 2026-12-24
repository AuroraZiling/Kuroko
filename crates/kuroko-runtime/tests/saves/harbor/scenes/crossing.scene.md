---
id: crossing
title: The Crossing
---

## start

@cg boat "Mira holds the lantern over the bow"
@stop bgs:wind fade=1s
@fx rain clear
@fx vignette intensity=0.5
@bgm lantern_song
<!-- @id crossing_001 -->
**Mira** (smile): Hold this. {speed=0.5}Do not let it go out.{/speed}

<!-- @id crossing_009 -->
@video waves
@hud hide
<!-- @id crossing_010 -->
@wait 300ms lock
@mode nvl
<!-- @id crossing_002 -->
The water is black, and the lantern makes a small room in it.

@set things = len(bag)
<!-- @id crossing_003 -->
There are {{coins}} coins left, and {{things}} things in the bag.

@mode nvl_clear
<!-- @id crossing_004 -->
Nobody speaks until the other side.

@mode adv
@hud show
@bg pier "The far pier, one light"
@show mira/smile pose=lean at=center_right
@move mira at=far_right duration=400ms
@set time = "night"
<!-- @id crossing_005 -->
**Mira**: There. That was not so hard.

## far | The Far Side

@camera reset
@prop all clear
@hide oto
<!-- @id crossing_006 -->
@choice
- Go up to the lights -> @jump #lights
- Go back with the boat [if: contains(bag, "ticket") && warmth < 1.0] -> @jump #back

## lights

<!-- @id crossing_007 -->
**Mira**: Then up.
@ending lights "Up to the Lights"

## back

@bg quay_{{time}}
<!-- @id crossing_008 -->
**Oto**: Once more, then.
@ending back "And Back Again"
