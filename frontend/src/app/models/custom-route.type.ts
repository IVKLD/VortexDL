import { Route } from '@angular/router';
import { RouteData } from '@app/models/route-data.type';

export type CustomRoute = {
    readonly data: RouteData;
} & Route;
