# DPSPULSE detailed snapshot v2 (upload) — contract
Live snapshot v1 unchanged (companion/overlay). WASM nw_snapshot returns v2 superset: all v1 fields + detail below. Numbers raw f64 rounded int where noted.

detail: {
 span_s, combat_time_s, idle_s, first_t, last_t,
 types: {name:count}, flags:{name:count},
 dropped_samples:[string<=20 truncated 160],
 unknown_powers:[{name,hits}], // category Unknown
 pet_attribution:[{owner,pet,damage,hits}],
 players:[{ // sorted damage desc, 17 golden
   name, handle, class, damage, dps, combat_dps, duration_s, in_combat_s,
   hits, crit_rate, ca_rate, avg_mult, max_hit, max_hit_power, healing, incoming,
   shielded, deaths, kills, encounters,
   powers:[{name,category,pet:bool,damage,hits,crit_rate,ca_rate,avg,max,base}],
   healing_powers:[{name,amount,hits,max}],
   taken_by_source:[{source,power,hits,damage,max}],
   taken_by_type:[{type,hits,damage,max}],
   shielding_powers:[{name,amount,hits,max}],
   death_log:[{t_rel,encounter,killer}],
   timeline:[dps per 5s bucket from first_t global], // bucket_s=5
   activations:[{t_rel,power,category,damage,base,crit:bool,flank:bool,deflected:bool}] // grouped same power within 1.0s, categorized only (not Proc/Unknown), cap 4000/player
 }],
 pets:[{owner,name,damage,hits,crit_rate,ca_rate,duration_s}], // split rows
 encounters:[{id,name,extra,class,start_rel,duration_s,damage,dps,
   players:[{name,damage,hits,crits,flanks,healing,deaths,
     powers:[{name,category,pet,damage,hits,crit_rate,ca_rate,avg,max}]}]}],
 bucket_s:5
}
Combat DPS ONE denominator everywhere: damage / sum durations of encounters player active in (in_combat_s). DPS = damage/duration_s wall. Label in UI.
Golden: parsed 155198 dropped 22, players 17, encounters 37 (9/20/8), Player 1 5084690794/13548 crit .464 ca .450 deaths16, Player 2 4626M/17423, Player 3 2681M/8188. Split pets total rows 33 target.
