.pragma library
function pad(value) { return value < 10 ? '0' + value : String(value) }
function formatClock(date, format, seconds, options) {
    var o = options || {}, hour = date.getHours(), minute = date.getMinutes()
    if (o.clockLoro !== false && hour % 12 === 11 && minute === 11) return '로로시'
    var h = o.clockHourCycle === '24' ? hour : (hour % 12 || 12)
    var periodMode = o.clockPeriod || (format === 'korean' ? 'none' : 'english')
    var period = periodMode === 'korean' ? (hour < 12 ? '오전' : '오후') : periodMode === 'english' ? (hour < 12 ? 'AM' : 'PM') : ''
    if (format === 'custom') {
        var values = {hour:String(h),hour02:pad(h),minute:pad(minute),second:pad(date.getSeconds()),period:period}
        return String(o.clockTemplate || '{period} {hour}:{minute}:{second}').replace(/\{(hour02|hour|minute|second|period)\}/g,function(_,key){return values[key]}).replace(/ +/g,' ').trim()
    }
    var hs = o.clockHourPadding ? pad(h) : String(h)
    var text = format === 'korean' ? hs + '시 ' + minute + '분' + (seconds ? ' ' + date.getSeconds() + '초' : '') : hs + ':' + pad(minute) + (seconds ? ':' + pad(date.getSeconds()) : '')
    return !period ? text : o.clockPeriodPosition === 'after' ? text + ' ' + period : period + ' ' + text
}
