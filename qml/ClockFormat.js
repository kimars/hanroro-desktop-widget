.pragma library
function pad(value) { return value < 10 ? '0' + value : String(value) }
function formatClock(date, format, seconds) {
    var hour = date.getHours(), minute = date.getMinutes()
    if (hour % 12 === 11 && minute === 11) return '로로시'
    var h = hour % 12 || 12
    if (format === 'korean')
        return h + '시 ' + minute + '분' + (seconds ? ' ' + date.getSeconds() + '초' : '')
    return (hour < 12 ? 'AM ' : 'PM ') + h + ':' + pad(minute) + (seconds ? ':' + pad(date.getSeconds()) : '')
}
