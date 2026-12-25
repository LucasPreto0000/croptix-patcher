(0, h.useEffect)(() => {
    const events = t._player?.eventSubscriptions?.()
    const updateOffset = (offset) => {
        if (offset === null || Math.abs(offset - subtitleOffset.current) < 0.05) return
        subtitleOffset.current = offset
        const renderer = r.current
        if (renderer?.video && !renderer.video.seeking) {
            renderer.timeOffset = offset
            renderer.setCurrentTime(renderer.video.currentTime + offset)
        }
    }
    const playhead = events?.playheadUpdate$?.subscribe(({ playheadData }) => {
        const video = r.current?.video ?? document.querySelector('video')
        if (video && !video.seeking)
            updateOffset(aEpisodeSubtitleOffset(video.currentTime, playheadData))
    })
    const media = events?.mediaResolving$?.subscribe(() => {
        subtitleOffset.current = 0
        if (r.current) r.current.timeOffset = 0
    })
    return () => {
        playhead?.unsubscribe()
        media?.unsubscribe()
        subtitleOffset.current = 0
    }
}, [t]),
