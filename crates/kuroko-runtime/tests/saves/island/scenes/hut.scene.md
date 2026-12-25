---
id: hut
title: The Hut
default_mode: bubble
---

## start | By the Fire

@bg hut "One room, a stove, two cups" transition=dissolve(0.5s)
@bgm tide volume=0.7
@stop se:drip
@bgs wind breeze lowpass=700 pan=0.2
@prop all clear
@show ada/smile at=center_left outfit=shirt
@show ben/normal at=center_right
<!-- @id hut_001 -->
**Ada**: The fire is yours.

@move ben at=right rotate=-6 opacity=0.8 duration=300ms
<!-- @id hut_002 -->
**Ben**: It is out.

<!-- @id hut_003 -->
Nobody says who let it.

@cg fire_low "Embers, two pairs of hands"
@camera reset
@animate camera stop
<!-- @id hut_004 -->
**Ada**: There. A little.

<!-- @id hut_005 -->
@choice
- Write home -> @jump #phone
- Sleep [if: shells > 2] -> @jump #sleep

## phone | One Bar of Signal

@bg hut
@mode chat as=ada
<!-- @id hut_006 -->
**Ada**: We are alive.

<!-- @id hut_007 -->
**Ben**: She means it.

<!-- @id hut_008 -->
Delivered.

@mode adv
<!-- @id hut_009 -->
**Ada**: Now we wait.
@ending answered "One Bar"

## sleep | The Tern

@cg fire "The stove, burning high"
@fx sparks clear
@bgm knock
<!-- @id hut_010 -->
Something knocks. It has {wave}wings{/wave}.
@ending tern "The Tern"
