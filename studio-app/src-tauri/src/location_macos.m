#import <Foundation/Foundation.h>
#import <CoreLocation/CoreLocation.h>

typedef void (*LocationCallback)(int, double, double, double, const char *, const char *, const char *);
@interface TrofeoLocation : NSObject <CLLocationManagerDelegate>
@property(nonatomic, strong) CLLocationManager *manager;
@property(nonatomic, strong) CLGeocoder *geocoder;
@property(nonatomic) LocationCallback callback;
@property(nonatomic) BOOL waitingForPermission;
- (void)request:(BOOL)prompt callback:(LocationCallback)callback;
@end
@implementation TrofeoLocation
- (instancetype)init {
    if ((self = [super init])) {
        self.manager = [CLLocationManager new];
        self.manager.delegate = self;
        self.manager.desiredAccuracy = kCLLocationAccuracyHundredMeters;
    }
    return self;
}
- (void)finish:(int)status location:(CLLocation *)location placemark:(CLPlacemark *)place {
    LocationCallback callback = self.callback;
    self.callback = NULL;
    self.waitingForPermission = NO;
    if (!callback) return;
    NSString *city = place.locality ?: place.administrativeArea ?: @"";
    NSString *district = place.subLocality ?: place.subAdministrativeArea ?: @"";
    callback(status, location.coordinate.latitude, location.coordinate.longitude,
             location ? location.horizontalAccuracy : 0,
             city.UTF8String, district.UTF8String, NSTimeZone.localTimeZone.name.UTF8String);
}
- (void)request:(BOOL)prompt callback:(LocationCallback)callback {
    self.callback = callback;
    CLAuthorizationStatus status = [CLLocationManager authorizationStatus];
    if (status == kCLAuthorizationStatusDenied || status == kCLAuthorizationStatusRestricted) {
        [self finish:2 location:nil placemark:nil];
    } else if (status == kCLAuthorizationStatusNotDetermined) {
        if (prompt) {
            self.waitingForPermission = YES;
            // macOS prompts automatically when a location service starts.
            [self.manager requestLocation];
        } else {
            [self finish:0 location:nil placemark:nil];
        }
    } else {
        [self.manager requestLocation];
    }
}
- (void)locationManager:(CLLocationManager *)manager didChangeAuthorizationStatus:(CLAuthorizationStatus)status {
    if (!self.callback) return;
    if (status == kCLAuthorizationStatusDenied || status == kCLAuthorizationStatusRestricted) {
        [self finish:2 location:nil placemark:nil];
    } else if (self.waitingForPermission && status != kCLAuthorizationStatusNotDetermined) {
        self.waitingForPermission = NO;
        [manager requestLocation];
    }
}
- (void)locationManager:(CLLocationManager *)manager didUpdateLocations:(NSArray<CLLocation *> *)locations {
    CLLocation *location = locations.lastObject;
    if (!self.callback) return;
    if (!location || location.horizontalAccuracy < 0) { [self finish:0 location:nil placemark:nil]; return; }
    self.geocoder = [CLGeocoder new];
    CLGeocoder *geocoder = self.geocoder;
    [geocoder reverseGeocodeLocation:location preferredLocale:[NSLocale localeWithLocaleIdentifier:@"zh_Hans_CN"] completionHandler:^(NSArray<CLPlacemark *> *places, NSError *error) {
        if (self.geocoder != geocoder) return;
        self.geocoder = nil;
        // Weather can still use the coordinates if the administrative lookup fails.
        [self finish:1 location:location placemark:places.firstObject];
    }];
}
- (void)locationManager:(CLLocationManager *)manager didFailWithError:(NSError *)error {
    [self finish:error.code == kCLErrorDenied ? 2 : 0 location:nil placemark:nil];
}
@end
static TrofeoLocation *service;
static CLGeocoder *labelGeocoder;
void trofeo_location_request(bool prompt, LocationCallback callback) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!service) service = [TrofeoLocation new];
        [service request:prompt callback:callback];
    });
}
void trofeo_location_stop(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        [labelGeocoder cancelGeocode];
        labelGeocoder = nil;
        service.callback = NULL;
        service.waitingForPermission = NO;
        [service.manager stopUpdatingLocation];
        [service.geocoder cancelGeocode];
        service.geocoder = nil;
    });
}

// Resolve a saved browser fix; this does not start CLLocationManager or ask permission.
void trofeo_location_reverse(double latitude, double longitude, LocationCallback callback) {
    dispatch_async(dispatch_get_main_queue(), ^{
        labelGeocoder = [CLGeocoder new];
        CLGeocoder *geocoder = labelGeocoder;
        CLLocation *location = [[CLLocation alloc] initWithLatitude:latitude longitude:longitude];
        [geocoder reverseGeocodeLocation:location preferredLocale:[NSLocale localeWithLocaleIdentifier:@"zh_Hans_CN"] completionHandler:^(NSArray<CLPlacemark *> *places, NSError *error) {
            if (labelGeocoder != geocoder) return;
            labelGeocoder = nil;
            CLPlacemark *place = places.firstObject;
            NSString *city = place.locality ?: place.administrativeArea ?: @"";
            NSString *district = place.subLocality ?: place.subAdministrativeArea ?: @"";
            callback(1, latitude, longitude, 0, city.UTF8String, district.UTF8String, "");
        }];
    });
}
