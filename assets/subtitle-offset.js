aEpisodeSubtitleOffset = (currentTime, playhead) => {
    const { streamTime, contentTime } = playhead ?? {}
    if (![currentTime, streamTime, contentTime].every(Number.isFinite) || contentTime < 0) return null
    const gap = streamTime - contentTime
    if (gap <= 0.05) return Math.abs(currentTime - streamTime) <= 0.35 ? 0 : null
    const streamDistance = Math.abs(currentTime - streamTime)
    const contentDistance = Math.abs(currentTime - contentTime)
    if (streamDistance <= 0.35 && contentDistance - streamDistance > 0.05) return -gap
    if (contentDistance <= 0.35 && streamDistance - contentDistance > 0.05) return 0
    return null
},
