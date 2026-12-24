---
id: quay
title: The Quay
---

## start | Low Tide

@bg quay_{{time}} "A quay at dusk, nets drying on a rail"
@bgm tide fade=1s volume=0.8 loop_start=1.5
@bgs sea waves volume=0.6
@bgs wind breeze
@fx rain intensity=0.4
@set persistent.visits += 1
<!-- @id quay_001 -->
The boats lie on the mud, leaning on one another like old men.

@show mira/normal at=left outfit=dress enter=slide_left
@show oto/normal at=(0.8, 1) scale=0.9 flip=true z=2
<!-- @id quay_002 -->
**Mira**: You are late, {{player.name}}. {w=0.4}{do: @se gull}The {ruby:tide|water} will not wait.

@prop lantern "A paper lantern, lit" at=(0.5, 0.4) size=0.3
@camera zoom=1.2 pan=(-0.05, 0.02) duration=600ms
<!-- @id quay_003 -->
**Oto** as "The Ferryman" (voice=oto_001): Two coins for the crossing.

<!-- @id quay_004 -->
@choice
- Pay him -> @set coins -= 2; @set bag += "ticket"; @jump #crossing
- Fish for it [if: coins > 0] -> @jump #fishing
- Swim [disabled_if: !umbrella, hint: "In this weather?"] -> @jump crossing#far

## fishing | Three Tries

<!-- @id quay_005 -->
@call ui:Fish(tries=3) -> coins

@if coins > 1
@set warmth *= 1.5
<!-- @id quay_006 -->
**Mira** (smile): Look at them jump!
@else
<!-- @id quay_007 -->
**Mira**: Not one. Not even a small one.
@endif

## crossing | The Crossing

@set umbrella = true
@jump crossing#start
