-- The algorithm of Cinderblock. Bits: valid, source, removed of items, early of bases.
-- Hashes: place and count of items, missing and item of bases.
-- Lists: u:x bases that use x, b:x bases of x, i:b inputs of b.
local call, what = redis.call, ARGV[1]
local function list(k) return call('LRANGE', k, 0, -1) end
local function bit(k, x) return call('GETBIT', k, x) == 1 end
local function last(b)
  local m = 0
  for _, p in ipairs(list('i:' .. b)) do
    m = math.max(m, tonumber(call('HGET', 'place', p) or 0))
  end
  return m
end

local function rise(queue)
  local up = {}
  while #queue > 0 do
    local x = table.remove(queue)
    if not bit('valid', x) and not bit('removed', x) then
      local place = tonumber(call('HGET', 'place', x) or 0)
      local source = call('GETBIT', 'source', x)
      local any, early, holding = source == 1, source, {}
      for _, b in ipairs(list('b:' .. x)) do
        if call('HGET', 'missing', b) == '0' then
          any = true
          local l = last(b)
          holding[#holding + 1] = {b, l}
          if l < place then early = early + 1 end
        end
      end
      if any then
        if place == 0 or early == 0 then
          place = call('INCR', 'clock')
          call('HSET', 'place', x, place)
        end
        early = source
        for _, h in ipairs(holding) do
          if h[2] < place then
            early = early + 1
            call('SETBIT', 'early', h[1], 1)
          end
        end
        call('SETBIT', 'valid', x, 1)
        call('HSET', 'count', x, early)
        up[#up + 1] = tonumber(x)
        for _, b in ipairs(list('u:' .. x)) do
          if call('HINCRBY', 'missing', b, -1) == 0 then
            local y = call('HGET', 'item', b)
            if not bit('valid', y) then
              queue[#queue + 1] = y
            elseif last(b) < tonumber(call('HGET', 'place', y)) then
              call('SETBIT', 'early', b, 1)
              call('HINCRBY', 'count', y, 1)
            end
          end
        end
      end
    end
  end
  return up
end

if what == 'add' then
  local x, b = ARGV[2], ARGV[3]
  if #ARGV == 3 then
    if call('SETBIT', 'source', x, 1) == 0 then call('HINCRBY', 'count', x, 1) end
  else
    local missing = 0
    for i = 4, #ARGV do
      call('RPUSH', 'u:' .. ARGV[i], b)
      call('RPUSH', 'i:' .. b, ARGV[i])
      if not bit('valid', ARGV[i]) then missing = missing + 1 end
    end
    call('RPUSH', 'b:' .. x, b)
    call('HSET', 'item', b, x)
    call('HSET', 'missing', b, missing)
    if missing == 0 and bit('valid', x) and last(b) < tonumber(call('HGET', 'place', x)) then
      call('SETBIT', 'early', b, 1)
      call('HINCRBY', 'count', x, 1)
    end
  end
  return rise({x})
end
local queue = {}
if what == 'restore' then
  for i = 2, #ARGV do
    call('SETBIT', 'removed', ARGV[i], 0)
    queue[#queue + 1] = ARGV[i]
  end
  return rise(queue)
end
local gone = {}
for i = 2, #ARGV do
  if call('SETBIT', 'removed', ARGV[i], 1) == 0 and bit('valid', ARGV[i]) then
    queue[#queue + 1] = ARGV[i]
    gone[ARGV[i]] = true
  end
end
local down = {}
while #queue > 0 do
  local x = table.remove(queue)
  if bit('valid', x) then
    call('SETBIT', 'valid', x, 0)
    down[#down + 1] = x
    for _, b in ipairs(list('u:' .. x)) do
      call('HINCRBY', 'missing', b, 1)
      if call('SETBIT', 'early', b, 0) == 1 then
        local y = call('HGET', 'item', b)
        if call('HINCRBY', 'count', y, -1) == 0 and bit('valid', y) then queue[#queue + 1] = y end
      end
    end
  end
end
local again, back, out = {}, {}, {}
for i, x in ipairs(down) do again[i] = x end
for _, x in ipairs(rise(again)) do back[x] = true end
for _, x in ipairs(down) do
  x = tonumber(x)
  if not back[x] then out[#out + 1] = x end
end
return out
