---
id: night3
title: The Third Night
chapter: 3
---

## start | The Archive

@bg archive "A narrow room of shelves with tape reels and logbooks, one bare bulb" transition=fade_black(1.2s) wait
@bgm night fade=2s volume=0.5
@show sena/normal at=far_right enter=fade(0.5s)

<!-- @id night3_001 -->
On the third night Sena opens a door you had taken for a cupboard.

<!-- @id night3_002 -->
**Sena** (normal, voice=sena_030): They want everything in boxes by Sunday. Forty-four years of paper. I thought we'd see what it is before it's a box.

<!-- @id night3_003 -->
The logbooks stand by year. All of them are green but one. {w=0.4}That one has been wet, and has dried again, a long time ago.

@se paper
@mode nvl

<!-- @id night3_004 -->
"November the ninth." The handwriting is round and upright, a school hand. "Wind south, nine. Thirty-one boats out."

<!-- @id night3_005 -->
"22:05, at the bar, four point two. 22:10, four point four. 22:15, four point seven." {w=0.4}It goes on like that down the page, every five minutes, and there is not one line that slopes.

<!-- @id night3_006 -->
"Marigold in. Second Chance in. Aurora in." {w=0.4}Thirty names, and a small neat tick beside each.

<!-- @id night3_007 -->
The last line says: "Halcyon?" {w=0.6}There is no tick.

@mode adv

@if pages > 0
<!-- @id night3_008 -->
Four point two. Four point four. Four point seven. {w=0.4}You have a page like that in your coat. {speed=0.5}You wrote it two nights ago.{/speed}
@set suspects = true
@endif

<!-- @id night3_009 -->
@choice
- "Who wrote this?" -> @jump #who
- "What happened to the thirty-first?" -> @set trust.iwao += 1; @jump #thirtyfirst
- Show her the page from your coat [if: suspects] -> @set trust.vesper += 1; @set trust.sena += 1; @set told_sena = true; @jump #page

## who

<!-- @id night3_010 -->
**Sena** (normal, voice=sena_031): The first operator. She was nineteen. My grandmother went to school with her. {w=0.3}She said she was the only girl who ever got told off for whispering, and it was because she did it so clearly.

<!-- @id night3_011 -->
**Sena** (tired, voice=sena_032): They never found her. The wall went, and half of this room. {w=0.4}They built it again a yard further back, and nobody wrote down why.

@jump #boxes

## thirtyfirst

<!-- @id night3_012 -->
**Sena** (smile, voice=sena_033): It came in at noon the next day, with no mast and no radio and a boy of seventeen at the wheel. {w=0.4}You've spoken to him. He's got a cat now.

<!-- @id night3_013 -->
You look at the question mark. {w=0.4}It is the only thing on the page that was written fast.

@set persistent.knows_halcyon = true
@jump #boxes

## page | The Same Hand

<!-- @id night3_014 -->
She puts your page beside the wet one. She does it twice, once with the one on the left, once with the other.

<!-- @id night3_015 -->
**Sena** (worried, voice=sena_034): Where did you hear this?

<!-- @id night3_016 -->
"Past the end of the dial."

<!-- @id night3_017 -->
**Sena** (worried, voice=sena_035): There's nothing past the end of the dial. {w=0.5}I've been here six years. I've looked.

<!-- @id night3_018 -->
**Sena** (tired, voice=sena_036): I've looked quite often.

@jump #boxes

## boxes

<!-- @id night3_019 -->
You carry the years out to the corridor, one arm at a time. She does not put the wet one in a box. {w=0.3}She puts it on the desk, beside the green receiver, and neither of you remarks on it.

@bg studio_clear transition=dissolve(0.8s) wait
@show sena/normal at=far_right
@bgs hum hum fade=1s volume=0.3
@se switch
@prop onair_lit "The lamp, lit" at=(0.5, 0.14) size=0.12

<!-- @id night3_020 -->
"The weather at midnight. Wind south, backing. Glass falling. {w=0.4}Small craft are advised to come in by tomorrow evening."

@se switch
@prop onair_lit clear
@se static

<!-- @id night3_021 -->
**Iwao** (voice=iwao_015): Halcyon. Fourteen miles, two on board. I heard you, Merrow. {w=0.4}I'll haul tomorrow and come in on the tide.

<!-- @id night3_022 -->
**Iwao** (voice=iwao_016): All well.

@hide sena exit=fade(0.6s)
<!-- @id night3_023 -->
At two she goes to sleep, or lies down and shuts her eyes, which is what you do when somebody is packing up your life.

<!-- @id night3_024 -->
@call ui:Tuner(night=3) -> heard

@if heard == "numbers"
@set trust.vesper += 1
@set pages += 1
@bgm numbers fade=2s volume=0.5
@fx vignette intensity=0.6 duration=1s

<!-- @id night3_025 -->
**Vesper** as "A voice" (voice=vesper_004): Six point one at the bar. {w=0.5}Thirty in. {w=0.7}Halcyon, Halcyon, is anybody there?

<!-- @id night3_026 -->
You look at the logbook. You look at the clock. {w=0.4}It is five past two, and in the noise it is still the ninth of November.

@fx vignette duration=1s clear
@bgm night fade=2s volume=0.5
@elif heard == "music"
@set trust.sena += 1
<!-- @id night3_027 -->
The orchestra plays the same dance as on the first night. From behind the boxes comes a voice that ought to be asleep, and it hums along, a little flat.
@elif heard == "ship"
@set trust.iwao += 1
<!-- @id night3_028 -->
**Iwao** (voice=iwao_017): Tell me something, Merrow. When they switch you off, will you leave the lamp on? The red one?

<!-- @id night3_029 -->
You say that you will ask. {w=0.3}You do not know whom.
@else
<!-- @id night3_030 -->
Noise, from one end to the other. You do not mind it so much any more.
@endif

@jump #choice

## choice | One Night Left

@show sena/normal at=far_right enter=fade(0.5s)
<!-- @id night3_031 -->
**Sena** (normal, voice=sena_037): Tomorrow's the last one. {w=0.3}At four I pull the lever, and that's that.

<!-- @id night3_032 -->
**Sena** (normal, voice=sena_038): There's not much to do, on a last night. {w=0.4}So you'd better know what you want to have done.

<!-- @id night3_033 -->
@choice
- Climb the mast with Sena, and see the eleven harbors [disabled_if: trust.sena < 3, hint: "She has not asked you to come up"] -> @set route = "sena"; @jump sena#start
- Keep the ship channel open until the last boat is in -> @set route = "iwao"; @jump iwao#start
- Go past the end of the dial, and stay there [disabled_if: pages == 0, hint: "There is nothing past the end of the dial, as far as you know"] -> @set route = "vesper"; @jump vesper#start
- Go home early. It is over anyway -> @set route = "none"; @jump #early

## early | Dead Air

@bg shore_night transition=fade_black(1.2s) wait
@hide all
@stop bgs:hum fade=1s
@bgm night volume=0.4 fade=2s

<!-- @id night3_034 -->
On the last night you read the weather at midnight, and it is bad weather. At one you say that you have a bus to catch.

<!-- @id night3_035 -->
There is no bus at one. {w=0.4}Sena does not say so. She gives you your hat.

<!-- @id night3_036 -->
From the harbor you see the red lamp, on and off. You are at the third street when the wind turns.

@se thunder
<!-- @id night3_037 -->
Nine miles out, eleven, fourteen, a man presses a button and says a name. {w=0.6}He lets go. He waits as long as is polite. {w=0.6}He says it again.

@stop all fade=2s
<!-- @id night3_038 -->
You read it in the paper a week later, four lines long. {w=0.3}"Halcyon put in forty miles north, one day late, mast lost. Skipper and cat unhurt. The skipper has sold the boat."

<!-- @id night3_039 -->
You have to read it twice to see that the last line is not a mistake.

@set persistent.broadcasts += 1
@ending dead_air "Dead Air"
