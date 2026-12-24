---
id: night1
title: The First Night
chapter: 1
---

## start | Four Nights Left

@bg shore_night "The harbor of Cape Merrow at midnight, a lattice mast on the hill with one red lamp" transition=fade_black(1.6s) wait
@bgs sea sea fade=2s volume=0.5
@bgm night fade=3s volume=0.7

@if persistent.broadcasts > 0
<!-- @id night1_001 -->
You know this road. You know how many steps there are, and which one is loose. You climb them anyway, as if for the first time.

@endif
<!-- @id night1_002 -->
The last bus leaves you at the harbor and takes its lights with it.

<!-- @id night1_003 -->
Above the roofs there is a hill, on the hill there is a mast, and on the mast there is one red lamp, going on and off as if it were breathing.

<!-- @id night1_004 -->
The job was in the paper, four lines long. {w=0.3}"Night operator. Cape Merrow Radio. Midnight to four. Four nights."

<!-- @id night1_005 -->
You had to read it twice to see that the last line was not a mistake.

@se door
@bg studio_clear "A small control room, a wide desk of dials, a window over the black sea" transition=dissolve(1s) wait
@bgs hum hum fade=1s volume=0.35
@stop bgs:sea fade=2s

<!-- @id night1_006 -->
The room at the top is warm and smells of dust and solder. Everything in it hums, each thing on its own note.

@show sena/normal at=far_right enter=slide_right(0.5s)

<!-- @id night1_007 -->
**Sena** (normal, voice=sena_001): You're early. {w=0.3}Nobody's ever early for this.

<!-- @id night1_008 -->
**Sena** (normal, voice=sena_002): Sena. I keep the transmitter alive. You keep the people awake. That's the whole company.

<!-- @id night1_009 -->
@choice
- "What happened to the last operator?" -> @set trust.sena += 1; @jump #last
- "Why only four nights?" -> @jump #four

## last

<!-- @id night1_010 -->
**Sena** (smile, voice=sena_003): Retired. Thirty-one years, and he took the good chair with him.

<!-- @id night1_011 -->
**Sena** (normal, voice=sena_004): So now there are four nights left, and a bad chair.

<!-- @id night1_012 -->
You sit down in it. It leans to the left, like somebody listening.

@jump #rules

## four

<!-- @id night1_013 -->
**Sena** (tired, voice=sena_005): Because on Sunday at four in the morning they switch us off. The boats have satellites now.

<!-- @id night1_014 -->
**Sena** (tired, voice=sena_006): I told them a satellite never wished anybody good night. They wrote that down. {w=0.4}I don't think they wrote it down for me.

<!-- @id night1_015 -->
She says it to the transmitter and not to you.

@jump #rules

## rules | How It Is Done

<!-- @id night1_016 -->
**Sena** (normal, voice=sena_007): All right. Three rules.

<!-- @id night1_017 -->
**Sena** (normal, voice=sena_008): One. On the hour, the weather. Read it slowly. Somebody is writing it down with cold hands.

<!-- @id night1_018 -->
**Sena** (normal, voice=sena_009): Two. Between the hours, music. Nothing with a clarinet, or the baker telephones.

<!-- @id night1_019 -->
**Sena** (normal, voice=sena_010): Three. If a boat calls, you answer. Whatever you are doing. {w=0.4}Even if you have nothing to tell them.

<!-- @id night1_020 -->
@choice
- "What if I say the wrong thing?" -> @set trust.sena += 1; @jump #wrong
- "I can do that." -> @jump #air

## wrong

<!-- @id night1_021 -->
**Sena** (smile, voice=sena_011): Then you say it, and after that you say the right thing. It's radio. It's gone before anybody can be sure.

@jump #air

## air | On the Air

@prop onair "A lamp that says ON AIR, dark" at=(0.5, 0.14) size=0.12 enter=fade(0.4s)

<!-- @id night1_022 -->
It is one minute to midnight. She puts a sheet of paper in front of you, and her finger on a switch.

<!-- @id night1_023 -->
**Sena** (normal, voice=sena_012): When the lamp goes on, the sea can hear you.

@se switch
@prop onair_lit "The lamp, lit" at=(0.5, 0.14) size=0.12
@prop onair clear
@bgm night volume=0.35 fade=1s

<!-- @id night1_024 -->
@choice
- Read it as it is written -> @set style = "plain"; @jump #plain
- Say good evening first -> @set style = "warm"; @set trust.iwao += 1; @jump #warm

## plain

<!-- @id night1_025 -->
"This is Cape Merrow Radio, on thirteen-ten. The weather at midnight. Wind south, light. Sea calm. Visibility good."

<!-- @id night1_026 -->
Your voice goes out through the wall, up the mast, and does not come back.

@jump #afterair

## warm

<!-- @id night1_027 -->
"Good evening. {w=0.3}Wherever you are, somebody is awake here as well."

<!-- @id night1_028 -->
You can feel Sena look at you. Then you read the weather: wind south, sea calm, visibility good.

<!-- @id night1_029 -->
Your voice goes out through the wall, up the mast, and does not come back. But it left, you think, with its coat buttoned.

@jump #afterair

## afterair

@se switch
@prop onair_lit clear
@bgm night volume=0.7 fade=2s

<!-- @id night1_030 -->
**Sena** (smile, voice=sena_013): Not bad. You left a gap after "calm". People like a gap.

@se static
<!-- @id night1_031 -->
A lamp jumps on the second receiver, the green one. Out of the noise comes a man, very far away, as if he were talking in a tin.

<!-- @id night1_032 -->
**Iwao** (voice=iwao_001): Merrow, Merrow, this is Halcyon.

<!-- @id night1_033 -->
Sena does not move. She only lifts three fingers. {w=0.4}Rule three.

<!-- @id night1_034 -->
@choice
- "Halcyon, this is Merrow. Go ahead." -> @set trust.iwao += 1; @jump #halcyon
- Look at Sena until she tells you what to say -> @set trust.sena += 1; @jump #halcyon_sena

## halcyon_sena

<!-- @id night1_035 -->
**Sena** (normal, voice=sena_014): You say his name, then ours, then you let go of the button. {w=0.3}The letting go is what people forget.

<!-- @id night1_036 -->
You say his name, then yours, and let go.

@jump #halcyon

## halcyon | The Halcyon

<!-- @id night1_037 -->
**Iwao** (voice=iwao_002): A new voice! {w=0.3}Good. The old one had started to sound like me.

<!-- @id night1_038 -->
**Iwao** (voice=iwao_003): Halcyon, nine miles out, two on board, one of them a cat. All well. {w=0.4}That's all. I only call to say that.

<!-- @id night1_039 -->
You write it into the log, because there is a column for it. {w=0.3}"00:14. Halcyon. All well."

<!-- @id night1_040 -->
You turn back a page, then ten. It is there every night, in another hand: "Halcyon. All well. Halcyon. All well."

<!-- @id night1_041 -->
**Sena** (smile, voice=sena_015): Captain Iwao. He's been calling since before I was born. I think he'd have to swim home if we didn't answer.

@jump #dial

## dial | The Midnight Band

<!-- @id night1_042 -->
By two o'clock Sena is asleep on a coil of cable. You are alone with the green receiver and its big brown dial.

@hide sena exit=fade(0.6s)

<!-- @id night1_043 -->
She told you to leave it on the ship channel. {w=0.4}She also told you that after midnight the air gets longer, and the dial finds things from very far away.

<!-- @id night1_044 -->
You put your hand on the dial.

<!-- @id night1_045 -->
@call ui:Tuner(night=1) -> heard

@if heard == "music"
@jump #music
@elif heard == "numbers"
@jump #numbers
@elif heard == "ship"
@jump #ship
@else
@jump #nothing
@endif

## music

@set trust.sena += 1
@bgm radio fade=1s volume=0.6
<!-- @id night1_046 -->
A dance orchestra, from a country where it is already morning. It fades and comes back, like something carried across a field.

@show sena/tired at=far_right enter=fade(0.5s)
<!-- @id night1_047 -->
**Sena** (tired, voice=sena_016): Mm. {w=0.4}Leave that.

<!-- @id night1_048 -->
She does not open her eyes. One of her feet is keeping time.

@jump #end

## ship

@set trust.iwao += 1
<!-- @id night1_049 -->
You leave it where it was. A little after three there is a click, and a man clears his throat nine miles away.

<!-- @id night1_050 -->
**Iwao** (voice=iwao_004): Not calling. {w=0.3}Just looking whether the light's on.

<!-- @id night1_051 -->
"It's on," you say.

<!-- @id night1_052 -->
**Iwao** (voice=iwao_005): Then I'll have my tea.

@jump #end

## numbers

@set trust.vesper += 1
@set pages += 1
@stop bgm fade=1s
@bgm numbers fade=3s volume=0.5
@fx vignette intensity=0.6 duration=1s
<!-- @id night1_053 -->
At the very end of the scale, past the last printed number, there is a place where the noise gets thin. {w=0.4}Behind it, somebody is reading.

<!-- @id night1_054 -->
**Vesper** as "A voice" (voice=vesper_001): ...four point two. {w=0.5}Four point four. {w=0.5}Four point seven. {w=0.7}Is anybody there?

<!-- @id night1_055 -->
It is a girl's voice, young, and careful, and so tired that it has gone past tired and out the other side.

<!-- @id night1_056 -->
You reach for the button. The noise closes over her like water.

@fx vignette duration=1s clear
<!-- @id night1_057 -->
You write down the three numbers. {w=0.3}There is no column for that.

@jump #end

## nothing

<!-- @id night1_058 -->
Noise. {w=0.3}You turn the dial from one end to the other and back, and it is noise, all of it, as wide as the sea.

<!-- @id night1_059 -->
But it is not the same everywhere. You had not known that.

@jump #end

## end

@bgm night fade=2s volume=0.7
@show sena/normal at=far_right enter=fade(0.5s)
<!-- @id night1_060 -->
At four you read the last weather. Sena pulls down a lever, and the whole house stops humming, one note after the other.

@stop bgs:hum fade=1s

<!-- @id night1_061 -->
**Sena** (smile, voice=sena_017): One down. {w=0.3}See you tonight, early bird.

@bg shore_dawn "The harbor before sunrise" transition=dissolve(1.4s) wait
@hide all
@jump night2#start
