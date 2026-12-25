---
id: shore
title: The Shore
---

## start | Washed Ashore

@bg shore "A grey beach, one boat upside down"
@bgm surf next=tide fade=1s pan=-0.3 lowpass=900
@se drip loop volume=0.4 pan=0.5
@fx sparks intensity=0.5
@camera zoom=1.1 roll=6
@animate camera breathe
@set persistent.nights += 1
<!-- @id shore_001 -->
{b}Nobody{/b} is here. {i}Only{/i} a {term:tern|bird} on the {font=letter}keel{/font}.

@show ada/normal at=left tint=#8fa8d8 rotate=4 opacity=0.9
@show ben/normal at=right blend=screen
@animate ada sway
@fx sepia on=ada intensity=0.6
@random luck = 1..6
<!-- @id shore_002 -->
**Ada**: I rolled {{luck}}. That is what we have.

@prop lamp "An oil lamp" at=(0.5, 0.4) size=0.25 blend=add rotate=-4
@animate prop:lamp sway
@animate ben nod
@heartbeat strength=0.6
<!-- @id shore_003 -->
**Ben** (grin): Then we ask the sky.

@call #weather(who="Ben", asked=2) -> sky
<!-- @id shore_004 -->
**Ada**: So it is {{sky}}.

<!-- @id shore_005 -->
@choice timeout=5s default=2
- Look for {term:tern|the bird} -> @set shells += 1; @call #search(times=2); @jump hut#start
- Go inside -> @jump hut#start

## weather

@local roll = 0
@random local.roll = 1..6
<!-- @id shore_006 -->
{{local.who}} looks up, {{local.asked}} times, and counts to {{local.roll}}.

@call #cloud(size=local.roll) -> local.roll
<!-- @id shore_007 -->
**Ben**: {{local.roll}} clouds.
@if local.roll > 3
@return "rain"
@endif
@return "wind"

## cloud

@local seen = local.size + 1
<!-- @id shore_008 -->
One of them is as large as {{local.seen}} houses.
@return local.seen

## search

@set shells += local.times
<!-- @id shore_009 -->
**Ada** (smile): Shells, {{shells}} of them. No bird.
