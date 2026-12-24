---
id: iwao
title: The Halcyon
chapter: 4
---

## start | More Than Weather

@bg studio_rain transition=fade_black(1.2s) wait
@hide all
@bgs hum hum fade=1s volume=0.3
@bgs rain rain fade=2s volume=0.8
@bgm storm fade=3s volume=0.5
@show sena/worried at=far_right enter=slide_right(0.4s)

<!-- @id iwao_001 -->
On the last night the wind comes at ten, two hours before anybody said it would.

<!-- @id iwao_002 -->
**Sena** (worried, voice=sena_055): They're all in but one.

<!-- @id iwao_003 -->
You do not have to ask which. {w=0.3}You pull the bad chair up to the green receiver, and it leans toward it.

@se switch
@prop onair_lit "The lamp, lit" at=(0.5, 0.14) size=0.12
<!-- @id iwao_004 -->
"This is Cape Merrow. Wind south, eight, nine in the gusts. Visibility none, in fog. {w=0.4}Halcyon, if you hear this, call us."

<!-- @id iwao_005 -->
Midnight. Ten past. A quarter past. {w=0.5}There has never been a quarter past, not in thirty-one years of green books.

@se static
<!-- @id iwao_006 -->
**Iwao** (voice=iwao_019): Merrow... {w=0.5}Merrow, this is...

<!-- @id iwao_007 -->
**Iwao** (voice=iwao_020): It's more than weather, child.

<!-- @id iwao_008 -->
@choice
- "I'm here. Tell me what you see." -> @set trust.iwao += 1; @jump #see
- "What is your position, Halcyon?" -> @jump #position

## see

<!-- @id iwao_009 -->
**Iwao** (voice=iwao_021): My own hands. {w=0.4}The cat. {w=0.4}That's the whole list.

@jump #compass

## position

<!-- @id iwao_010 -->
**Iwao** (voice=iwao_022): If I knew that I'd be having my tea. {w=0.4}The compass went over the side with the mast. Four miles, maybe five. Off something.

@jump #compass

## compass | Four Miles, Maybe Five

<!-- @id iwao_011 -->
**Sena** (worried, voice=sena_056): He's got the hand set. It's got a loop on it. {w=0.3}If he turns it, we get louder and quieter. He can find us with it, if we keep talking.

<!-- @id iwao_012 -->
**Sena** (tired, voice=sena_057): If we keep talking. {w=0.4}You can't stop. Not to drink, not to think. If you stop, he's turning it at nothing.

<!-- @id iwao_013 -->
You press the button. {w=0.5}You find that you have nothing to tell him at all.

<!-- @id iwao_014 -->
@choice
- Read him the tide, every number, slowly -> @set talk = "tide"; @jump #tide
- Tell him about the first night, and the bus -> @set talk = "story"; @jump #story
- Ask Sena to play something, and leave the button down -> @set talk = "music"; @jump #record

## tide

<!-- @id iwao_015 -->
"At the bar, four point two. {w=0.4}Four point two. {w=0.4}Four point three." You read it off the gauge, and when there is nothing new on the gauge, you read it again.

<!-- @id iwao_016 -->
On the other side there is a very long silence. {w=0.6}It is not the kind that means nobody is there.

<!-- @id iwao_017 -->
**Iwao** (voice=iwao_023): ...I've heard this before.

@if knows_why
<!-- @id iwao_018 -->
You know. {w=0.4}You read on, and you read it as clearly as you can. A school hand, not one line that slopes.
@endif

@jump #louder

## story

<!-- @id iwao_019 -->
You tell him about the bus, and how it took its lights with it. You tell him about the bad chair and which way it leans. {w=0.3}You tell him what the paper said, all four lines.

<!-- @id iwao_020 -->
**Iwao** (voice=iwao_024): Four nights? {w=0.3}They took you on for four nights?

<!-- @id iwao_021 -->
"I thought it was a mistake," you say, and do not let go of the button.

@jump #louder

## record

@bgm radio volume=0.6 fade=1s
<!-- @id iwao_022 -->
Sena looks at the shelf for one second. Then she takes a record from the very back, one that has never been played. {w=0.4}It is a clarinet.

<!-- @id iwao_023 -->
It goes out over the whole black sea. {w=0.3}In the harbor a light goes on, above the bakery.

<!-- @id iwao_024 -->
**Iwao** (voice=iwao_025): What in God's name is that?

<!-- @id iwao_025 -->
"Can you hear it?"

<!-- @id iwao_026 -->
**Iwao** (voice=iwao_026): I should think they can hear it on the moon!

@bgm storm volume=0.5 fade=2s
@jump #louder

## louder | Louder, Quieter

<!-- @id iwao_027 -->
**Iwao** (voice=iwao_027): You're louder. {w=0.4}Now quieter. Now... wait. {w=0.5}There. There you are.

@cg fog "Fog and black water, the bow of a small boat, nothing else" transition=dissolve(1s)
<!-- @id iwao_028 -->
You shut your eyes, and then you see it better. A small boat with no mast, and an old man in it who holds a box over his head like an offering.

<!-- @id iwao_029 -->
An hour. {w=0.4}Your voice goes first at the edges, and then in the middle.

<!-- @id iwao_030 -->
**Sena** (voice=sena_058): Two miles. He's strong now. {w=0.3}Give me that, I'll do ten minutes. Drink something.

<!-- @id iwao_031 -->
And Sena, who hates to talk, tells the whole coast how to clean a valve.

@se thunder
@camera shake=0.7(0.5s)
<!-- @id iwao_032 -->
Then the light in the room goes. All of it at once, and with it the hum. {w=0.8}You have never heard this room without it.

@stop bgs:hum
@prop onair_lit clear
@bg studio_dark "The control room in the dark, only the window" transition=none
@show sena/worried

<!-- @id iwao_033 -->
**Sena** (worried, voice=sena_059): The line's down. There's the battery, but it's for the set or for the lamp on the mast. {w=0.4}Not both. Ten minutes. {w=0.3}Quick.

<!-- @id iwao_034 -->
@choice
- The set. He is steering by your voice -> @jump #voice
- The lamp. He is close enough to see it -> @jump #lamp

## voice

@se switch
<!-- @id iwao_035 -->
"Halcyon, this is Merrow. {w=0.3}We've lost the lamp. You'll have to come to me."

<!-- @id iwao_036 -->
**Iwao** (voice=iwao_028): I've been coming to you for forty years. {w=0.5}Go on. Say something.

<!-- @id iwao_037 -->
You say all of it. The names of the harbors, and the boats, and the thirty, and the days of the week. {w=0.5}At nine minutes you are saying only: here. Here. Here.

@jump #home

## lamp

@se switch
<!-- @id iwao_038 -->
"Halcyon, this is Merrow. {w=0.3}I'm going quiet now. Look up."

<!-- @id iwao_039 -->
It is the hardest thing you have done in four nights, letting go of a button.

@cg fog_light "The same fog, and in it, high up, a red glow" transition=dissolve(1.5s)
<!-- @id iwao_040 -->
On, off. On, off. {w=0.6}You stand at the window, the two of you, and breathe along.

@jump #home

## home | Harbor Lights

@stop bgs:rain fade=3s
@bgm morning fade=4s volume=0.6
@bg shore_dawn transition=dissolve(2s) wait
@hide all
@bgs sea sea fade=2s volume=0.5

<!-- @id iwao_041 -->
A little before four the fog turns from black to grey, and a piece of the grey comes round the pier.

@show iwao/grave at=center_left enter=slide_left(1s)
@show sena/normal at=center_right enter=fade(0.5s)

<!-- @id iwao_042 -->
He is smaller than his voice. He has a cat inside his coat, and it looks at you as if you had been late.

<!-- @id iwao_043 -->
**Iwao** (grave, voice=iwao_029): Which of you is Merrow?

<!-- @id iwao_044 -->
Sena points at you. You point at Sena.

<!-- @id iwao_045 -->
**Iwao** (laugh, voice=iwao_030): Ha! {w=0.4}Well. {w=0.3}Good evening, Merrow.

<!-- @id iwao_046 -->
He looks up at the mast for some time.

<!-- @id iwao_047 -->
**Iwao** (grave, voice=iwao_031): She'd have been sixty-three this year. {w=0.6}I'd have liked to say it to her. Only once. In person.

<!-- @id iwao_048 -->
"Say what?"

@if talk == "tide"
<!-- @id iwao_049 -->
**Iwao** (laugh, voice=iwao_032): That she read it well.
@else
<!-- @id iwao_050 -->
**Iwao** (laugh, voice=iwao_033): That I was home. All well.
@endif

@set persistent.knows_halcyon = true
<!-- @id iwao_051 -->
At four o'clock Sena goes up and pulls the lever. But she does it from outside, with the lamp on its own wire, and the lamp is not on any list.

<!-- @id iwao_052 -->
It is on now. {w=0.4}On, off. On, off. {w=0.4}You can see it from fourteen miles.

@set persistent.broadcasts += 1
@ending harbor_lights "Harbor Lights"
